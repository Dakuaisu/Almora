use super::{Client, ConfirmationError, DraftId, Money, OwnerRequest, Receipt, RequestId, Role};
use super::{
    DATABASE, Scratch, draft, effects, emit, open_sales, read_receipt, receipt_frame, send,
};
use crate::fixture;
use std::collections::BTreeMap;
use std::path::Path;
use std::{fs, io};

#[test]
fn competing_clients_with_identical_approval_receive_the_same_receipt() {
    compete(
        5,
        [(71, 1), (71, 1)],
        Dispatch {
            order: [0, 1],
            second: Second::Same,
        },
    );
}

#[test]
fn competing_clients_with_distinct_requests_for_one_draft_reject_the_second() {
    compete(
        5,
        [(71, 1), (72, 1)],
        Dispatch {
            order: [0, 1],
            second: Second::Rejected(ConfirmationError::DraftAlreadyPosted),
        },
    );
}

/// DEC-041: two bills for the last stock both post; the one delivered second goes below zero.
#[test]
fn competing_clients_for_last_stock_both_post_and_the_second_goes_below_zero() {
    for order in [[0, 1], [1, 0]] {
        compete(
            2,
            [(71, 1), (72, 2)],
            Dispatch {
                order,
                second: Second::Posted,
            },
        );
    }
}

struct Dispatch {
    order: [usize; 2],
    second: Second,
}

/// What the second delivered approval gets.
enum Second {
    /// The first's receipt (the same request).
    Same,
    Rejected(ConfirmationError),
    /// Its own receipt: a second bill.
    Posted,
}

fn compete(stock: u32, submissions: [(u64, u64); 2], dispatch: Dispatch) {
    // Given two explicit approvals from the same authority, at the same terms revision.
    let mut authority = fixture(stock);
    authority.register_draft(draft(2, 2)).unwrap();
    authority
        .set_unit_price(Money::from_minor_units(193))
        .unwrap();
    let approved = submissions.map(|(request, draft)| OwnerRequest {
        id: RequestId::new(request),
        review: authority.review(Role::Owner, DraftId::new(draft)).unwrap(),
    });
    let pristine = (i64::from(stock), 0, 1, 0, 0);
    assert_eq!(effects(&authority), pristine);

    // When: release both fresh clients, then decode and independently read back both sends.
    let scratch = [Scratch::new(), Scratch::new()];
    let mut clients = scratch
        .each_ref()
        .map(|dir| Client::start("sqlite_compete", &dir.0));
    for client in &mut clients {
        client.ready();
        assert_eq!(effects(&authority), pristine);
    }
    for (client, approval) in clients.iter_mut().zip(&approved) {
        client.write_frame(&approval.encode());
    }
    let sent = [0, 1].map(|i| {
        let request = clients[i].sent();
        assert_eq!(request, approved[i]);
        open_sales(&scratch[i].0.join(DATABASE))
            .session(Role::Owner)
            .retry_pending(request.id, |id, review| {
                assert_eq!((id, review), (request.id, &request.review));
            })
            .expect("exact approval must be committed by SEND");
        assert_eq!(effects(&authority), pristine, "dispatch before both sends");
        request
    });

    // Then: both clients are waiting for replies. Only now dispatch serially, in chosen order.
    let [first, second] = dispatch.order;
    let winner = &approved[first];
    let receipt = Receipt {
        draft_id: winner.review.draft().id(),
        invoice: 1,
        quantity: 2,
        total: Money::from_minor_units(386),
        received: None,
        due: None,
        customer_balance: None,
    };
    let mut requests = BTreeMap::from([(winner.id, (winner.review.clone(), receipt.clone()))]);
    let mut posted = BTreeMap::from([(receipt.draft_id, winner.id)]);
    let loser = &approved[second];
    let second_result = match dispatch.second {
        Second::Same => Ok(receipt.clone()),
        Second::Rejected(error) => Err(error),
        Second::Posted => Ok(Receipt {
            draft_id: loser.review.draft().id(),
            invoice: 2,
            ..receipt.clone()
        }),
    };
    let both = matches!(dispatch.second, Second::Posted);
    let mut received = [String::new(), String::new()];
    let pieces = i64::from(stock);
    for (step, (i, expected)) in [(first, Ok(receipt)), (second, second_result)]
        .into_iter()
        .enumerate()
    {
        let result = authority.confirm(Role::Owner, sent[i].id, &sent[i].review);
        assert_eq!(result, expected);
        if both && step == 1 {
            let second_receipt = result.clone().unwrap();
            requests.insert(loser.id, (loser.review.clone(), second_receipt.clone()));
            posted.insert(second_receipt.draft_id, loser.id);
            assert_eq!(effects(&authority), (pieces - 4, 772, 3, 2, 2));
        } else {
            assert_eq!(effects(&authority), (pieces - 2, 386, 2, 1, 1));
        }
        assert_eq!(authority.requests(), &requests);
        assert_eq!(authority.posted(), &posted);

        clients[i].write_frame(&response_frame(&result));
        received[i] = format!("RECEIVED {}", response_frame(&expected));
    }
    for (client, event) in clients.into_iter().zip(received) {
        assert_eq!(client.finish(), [event]);
    }
}

fn response_frame(result: &Result<Receipt, ConfirmationError>) -> String {
    match result {
        Ok(receipt) => receipt_frame(receipt),
        Err(error) => format!("REJECTED {error:?}"),
    }
}

pub(super) fn worker(database: &Path, input: &mut impl Iterator<Item = io::Result<String>>) {
    assert_eq!(
        fs::symlink_metadata(database).unwrap_err().kind(),
        io::ErrorKind::NotFound
    );
    let mut sales = open_sales(database);
    emit("READY");
    let approval = OwnerRequest::decode(&input.next().expect("explicit Owner approval").unwrap());
    let result = sales
        .session(Role::Owner)
        .confirm_pending(approval.id, &approval.review, |id, review| {
            send(&OwnerRequest {
                id,
                review: review.clone(),
            });
            let reply = input
                .next()
                .expect("authority must reply to each client")
                .unwrap();
            match reply.as_str() {
                "REJECTED DraftAlreadyPosted" => Err(ConfirmationError::DraftAlreadyPosted),
                frame => Ok(read_receipt(frame).expect("expected an authority response")),
            }
        })
        .expect("persist the Owner approval");
    emit(&format!("RECEIVED {}", response_frame(&result)));
}
