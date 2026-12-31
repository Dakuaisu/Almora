//! Screen dispatch: renders a tab's HTML from the current state.
use alm_core::confirmation::owner_billing;
use alm_core::{DraftId, Money, Role};

use crate::{Trial, backup, gst_print, refusal, text, views};

impl Trial {
    fn theme_template(&self) -> String {
        format!(
            r#"<template id="screen-theme" data-theme="{}" data-privacy="{}"></template>"#,
            self.prefs.theme().data_theme(),
            if self
                .prefs
                .present_money(Money::from_minor_units(0))
                .is_none()
            {
                "on"
            } else {
                "off"
            }
        )
    }

    pub(crate) fn reports_view(&self, role: Role) -> Result<views::ReportsView<'_>, String> {
        Ok(views::ReportsView {
            fixture: &self.posted,
            directory: &self.directory,
            book: self.posted.cashbook(),
            role,
            today: self.today()?,
            state: &self.reports,
        })
    }

    #[cfg(test)]
    pub(crate) fn render(&mut self, tab: &str) -> Result<String, String> {
        self.refresh()?;
        self.draw(tab)
    }

    pub(crate) fn draw(&mut self, tab: &str) -> Result<String, String> {
        let tab = if tab == "draft" { "bill" } else { tab };
        if let Some(installing) = self.installing_page() {
            let account = self
                .session
                .as_ref()
                .map_or(self.account.as_str(), alm_sync::GoTrueSession::email);
            return Ok(installing
                + &views::session_header(
                    (!self.signed_out()).then_some((account, self.role())),
                    self.simulated(),
                    self.sync.status,
                    self.utc_offset_minutes,
                    false,
                )
                + &self.theme_template());
        }
        let waiting = self.updates.ready().map(|version| version.to_string());
        if let (true, Some(config)) = (self.signed_out(), self.rest_config.as_ref()) {
            self.sync.drawn_locked = false;
            self.warns = false;
            return Ok(views::tabs(tab, self.role())
                + &views::session_header(
                    None,
                    self.simulated(),
                    crate::device::SyncStatus::Idle,
                    self.utc_offset_minutes,
                    false,
                )
                + &self.theme_template()
                + &crate::dev_authority::login_screen(config, &self.message));
        }
        if let Some(lock) = self.offline_lock() {
            self.sync.drawn_locked = true;
            if let Ok(day) = self.today() {
                self.drawn_today = Some(day);
            }
            let account = self
                .session
                .as_ref()
                .map_or(self.account.as_str(), alm_sync::GoTrueSession::email);
            return Ok(views::tabs_titled(
                tab,
                self.role(),
                Some(&views::Header {
                    title: "Connection needed".into(),
                    subtitle: String::new(),
                    actions: Some(""),
                }),
                waiting.as_deref(),
            ) + &views::session_header(
                Some((account, self.role())),
                self.simulated(),
                self.sync.status,
                self.utc_offset_minutes,
                true,
            ) + &self.theme_template()
                + &crate::dev_authority::locked_screen(lock, self.utc_offset_minutes)
                + &self.bill_question_modal(tab)?);
        }
        self.sync.drawn_locked = false;
        // DEC-034: a screen the role may not open is refused before anything is read for it.
        let blocked = crate::session_policy::screen(tab).filter(|capability| {
            tab != "review" && !alm_core::permissions::allows(self.role(), *capability)
        });
        let mut header = None;
        let body = match tab {
            _ if self.revoked => format!(
                r#"<div class="card" role="alert"><b>{}</b><div class="help">Choose another account:</div></div>{}"#,
                crate::trial::REVOKED,
                self.account_pills()
            ),
            _ if blocked.is_some() => views::denied(match tab {
                "dashboard" => "Dashboard",
                "gstsales" => "GST Sales",
                "gst" => "GST invoice",
                "products" => "Products",
                "suppliers" => "Suppliers",
                "order" => "Order Planner",
                "reports" => "Reports",
                "poprint" => "the purchase order print",
                _ => "this screen",
            }),
            "customers" => {
                let stored = self.held_stored();
                self.freshness(stored)?
                    + &views::customers_screen(
                        self.screen_rows(stored),
                        &self.posted,
                        &self.directory,
                        self.role(),
                        &self.customers,
                    )
                    .map_err(refusal)?
            }
            "expenses" => views::cashbook_screen(&views::CashBookView {
                fixture: &self.posted,
                book: self.posted.cashbook(),
                entry: self.cash_form.as_ref().map(|(draft, _)| draft),
                editing: self.cash_form.as_ref().and_then(|(_, id)| *id),
                deleting: self.cash_delete,
                notes: &self.cash_notes,
                role: self.role(),
                today: self.today()?,
            })
            .map_err(refusal)?,
            "dashboard" => {
                header = Some(views::Header {
                    title: "Dashboard".into(),
                    subtitle: format!(
                        "{} · {}",
                        self.shop_header()?.0,
                        views::period_labels(self.dash_period).0
                    ),
                    actions: None,
                });
                let (role, today, period) = (self.role(), self.today()?, self.dash_period);
                let detail = self.dash_detail.as_ref();
                let (posted, directory) = (&self.posted, &self.directory);
                views::dashboard_screen(posted, directory, role, today, period, detail)?
                    + &match detail {
                        Some(views::DashDetail::Collected) => views::collected_list(
                            posted,
                            role,
                            today,
                            period,
                            self.utc_offset_minutes,
                        )?,
                        Some(views::DashDetail::Ledger(id)) => views::customer_ledger(
                            self.screen_rows(self.held_stored()),
                            posted,
                            directory,
                            role,
                            id,
                            ("dashboard", "dash_detail_close"),
                        )
                        .map_err(refusal)?,
                        _ => String::new(),
                    }
            }
            "reorder" => views::reorder_screen(&self.posted, self.role()).map_err(refusal)?,
            "stock" => {
                let stored = self.held_stored();
                let counts = self.posted.stock_counts(self.role()).map_err(refusal)?;
                self.freshness(stored)?
                    + &views::stock_screen(
                        self.screen_rows(stored),
                        &self.posted,
                        self.role(),
                        &self.stock,
                        &counts,
                    )
                    .map_err(refusal)?
            }
            "godown" => {
                views::godown_screen(&self.posted, self.role(), &self.godown_query, &self.godown)
                    .map_err(refusal)?
            }
            "gstsales" => {
                if let Some(form) = &self.gst_form {
                    header = Some(views::Header {
                        title: "GST Invoice".into(),
                        subtitle: format!(
                            "{}  ·  not linked to stock or dues",
                            views::gst_form_number(form)
                        ),
                        actions: Some(
                            r#"<button type="button" class="btn ghost" data-action="gst_back">← Back to list</button>"#,
                        ),
                    });
                }
                views::gst_sales_screen(
                    &self.posted,
                    self.role(),
                    self.gst_form.as_ref().map(|form| (form, self.gst_typed)),
                    self.gst_question,
                )
                .map_err(refusal)?
            }
            "products" => views::products_screen(&self.posted, self.role(), &self.products)
                .map_err(refusal)?,
            "suppliers" => views::suppliers_screen(&self.posted, self.role(), &self.suppliers)?,
            "order" => {
                views::order_screen(&self.posted, self.role(), &self.order).map_err(refusal)?
            }
            "purchases" => {
                let products = self.purchase_displays();
                views::purchases_screen(
                    &self.posted,
                    self.role(),
                    &views::PurchasesView {
                        viewing: self.po_view,
                        receiving: self.receiving.as_ref(),
                        deleting: self.po_delete.map(|(id, _)| id),
                        products: &products,
                    },
                )?
            }
            "crates" => {
                let builder = self.crate_template_modal()?;
                views::crates_screen(&self.posted, self.role(), self.crate_delete)
                    .map_err(refusal)?
                    + &builder
            }
            "ratelist" => {
                let (today, role) = (self.today()?, self.role());
                let profile = self.shop_profile()?;
                let [name, tagline, _, mobile] = profile.header();
                let header = (name, tagline, mobile);
                views::ratelist_screen(&self.posted, role, &mut self.rates, header, today)
                    .map_err(refusal)?
            }
            "reports" => match self.require(alm_core::permissions::Capability::Reports) {
                Ok(role) => views::reports_page(&self.reports_view(role)?)?,
                Err(_) => views::denied("Reports"),
            },
            "settings" => {
                let role = self.role();
                let profile = match role {
                    Role::Owner => Some(views::ProfileForm {
                        profile: self.shop_profile()?,
                        version: self.shop_version(),
                        unsent: self.shop_unsent()?,
                        reorder_default: self.held_reorder_default(),
                    }),
                    Role::Manager => None,
                };
                let activity = match role {
                    Role::Owner => {
                        let mut rows = self
                            .held_stored()
                            .snapshot
                            .owner
                            .as_ref()
                            .map(|owner| owner.book.activity.clone())
                            .unwrap_or_default();
                        rows.extend(crate::device_log::rows(&self.device_root, &self.device_id));
                        rows.sort_by_key(|row| row.at_ms);
                        rows
                    }
                    Role::Manager => Vec::new(),
                };
                let backup = if role == Role::Owner {
                    if let Err(error) = self.compare_fill() {
                        self.warn(error);
                    }
                    let filling =
                        (self.fill_view()).map_or_else(String::new, |view| views::fill_card(&view));
                    let restored = match &self.restored {
                        Some((name, store)) => Some((name.as_str(), backup::summary(store)?)),
                        None => None,
                    };
                    let legacy = self.legacy.as_ref().map(|review| {
                        (
                            review.name.as_str(),
                            match &review.stage {
                                crate::legacy_import::Stage::DryRun(r) => {
                                    views::LegacyStage::DryRun(r)
                                }
                                crate::legacy_import::Stage::Imported {
                                    manifest,
                                    report,
                                    open,
                                } => views::LegacyStage::Imported(manifest, report, open),
                            },
                        )
                    });
                    views::backup_section(&self.backups(), restored.as_ref().map(|(n, s)| (*n, s)))
                        + &filling
                        + &views::legacy_card(&self.legacy_files(), legacy, self.simulated())
                        + &if self.rehearsal.is_some() {
                            String::new()
                        } else {
                            crate::dev_authority::card(
                                self.rest_config.as_ref(),
                                self.signed_in(),
                                self.not_remembered,
                            )
                        }
                } else {
                    String::new()
                };
                let folder = self.folder_view();
                let update = self.update_view();
                views::settings_screen(&views::SettingsView {
                    role,
                    folder: folder.as_ref(),
                    theme: self.prefs.theme(),
                    balance: self.prefs.balance_mode(),
                    privacy: self
                        .prefs
                        .present_money(Money::from_minor_units(0))
                        .is_none(),
                    update: &update,
                    held: (self.projection.checkpoint().map_err(text)?).map(|(number, _)| number),
                    profile: profile.as_ref(),
                    backup: &backup,
                    activity: &activity,
                    utc_offset_minutes: self.utc_offset_minutes,
                })
            }
            "counter" => {
                let today = self.today()?;
                header = Some(views::Header {
                    title: "Counter".into(),
                    subtitle: format!("{} · {}", self.shop_header()?.0, today.display()),
                    actions: None,
                });
                let now = (self.now_ms(), self.utc_offset_minutes);
                views::counter_screen(&self.posted, self.role(), today, now).map_err(refusal)?
            }
            "sales" => {
                let mut modal = self.sales_modal()?;
                let (role, today, filter) = (self.role(), self.today()?, &self.sales_filter);
                if let (true, Some(detail)) = (modal.is_empty(), &self.dash_detail) {
                    let minutes = self.utc_offset_minutes;
                    modal =
                        views::sales_detail(&self.posted, role, today, filter, detail, minutes)?;
                }
                let stored = self.held_stored();
                let mut html = self.freshness(stored)?;
                html += &modal;
                html + &views::sales_screen_with_inventory(
                    self.screen_rows(stored),
                    &self.posted,
                    role,
                    filter,
                    today,
                )
                .map_err(refusal)?
            }
            "review" => {
                // A review made under the customer's old name is not the bill drawn: it goes,
                // to be made again (review 2, point 5).
                if self.follow_rename()? {
                    self.posting.invalidate();
                    self.reviewed = None;
                }
                let stored = self.held_stored();
                let draft = self.current.as_ref().map(|(draft, _)| draft);
                let role = self.role();
                let priced = match draft {
                    Some(draft) => owner_billing::priced_draft(&self.posted, role, draft),
                    None => Err(alm_core::confirmation::ConfirmationError::DraftNotFound),
                };
                let signed_in = self.session.as_ref().map(|s| s.email().to_owned());
                let mut html = views::review_screen(&views::ReviewView {
                    role_is_owner: self.owner,
                    signed_in: signed_in.as_deref(),
                    simulated: self.simulated(),
                    draft,
                    priced,
                    catalog: &stored.snapshot.catalog,
                });
                if self.owner {
                    html += &views::posting_review(
                        self.today()?,
                        self.simulated(),
                        self.posting.pending(role),
                        self.current
                            .as_ref()
                            .and_then(|(draft, saved)| saved.then_some(draft)),
                        self.payment_view(),
                        self.entered
                            .filter(|entered| draft.is_some_and(|d| d.id() == entered.draft))
                            .or_else(|| self.kept_payment()),
                    );
                }
                html += &self.freshness(stored)?;
                html + &self.account_pills()
            }
            "rateprint" => {
                let role = self.require(alm_core::permissions::Capability::RateList)?;
                let today = self.today()?;
                // `rateListHTML`'s header: the saved name, tagline and mobile (L11507).
                let profile = self.shop_profile()?;
                let [name, tagline, _, mobile] = profile.header();
                let html = self
                    .posted
                    .rate_list_html(role, &mut self.rates, (name, tagline, mobile), today)
                    .map_err(refusal)?
                    .ok_or("Tick at least one item first")?;
                views::print_page(
                    &html,
                    "Rate List",
                    "Rate list for the ticked items.",
                    true,
                    r#"<button class="btn" type="button" data-action="screen" data-tab="ratelist">Close</button>"#,
                )
            }
            "gst" if !self.owner => views::denied("GST invoice"),
            "gst" => {
                let profile = self.shop_profile()?;
                let seller = gst_print::Seller::of(&profile);
                let invoice = self.gst_invoice(self.gst_view, &seller)?;
                // printHTML's title: "GST-Invoice-" + fyStr(date) + "-" + no.
                let title = format!(
                    "GST-Invoice-{}",
                    invoice
                        .invoice_number()
                        .trim_start_matches("ALM/")
                        .replace('/', "-")
                );
                header = Some(views::Header {
                    title: format!("GST Tax Invoice — INV-{}", invoice.record.number.0),
                    subtitle: String::new(),
                    actions: Some(""),
                });
                let contact = self.gst_contact(&invoice);
                let html = gst_print::invoice_html(&invoice, &seller, contact.as_ref())?;
                views::gst_screen(&html, &title)
            }
            "estimate" => {
                let id = self
                    .print_view
                    .as_deref()
                    .and_then(|text| DraftId::parse(text).ok())
                    .ok_or("No bill selected.")?;
                let html = self.estimate_html(id)?;
                let role = self.require(alm_core::permissions::Capability::PrintEstimate)?;
                let mode = self.prefs.balance_mode();
                let bill = self.posted.bill_preview(role, id, mode).map_err(refusal)?;
                let balance = if bill.can_toggle {
                    let at = |mode| {
                        self.posted
                            .bill_preview(role, id, mode)
                            .map(|preview| preview.balance)
                            .map_err(refusal)
                    };
                    Some((
                        mode,
                        at(alm_core::confirmation::BalanceMode::AsOnBillDate)?,
                        at(alm_core::confirmation::BalanceMode::Latest)?,
                    ))
                } else {
                    None
                };
                views::invoice_screen(&views::InvoiceView {
                    id,
                    invoice: bill.invoice,
                    customer: &bill.customer,
                    date: bill.date,
                    html: &html,
                    fresh: self.invoice_fresh,
                    balance,
                })
            }
            "poprint" => {
                let number = self
                    .print_view
                    .as_deref()
                    .and_then(|text| text.parse::<u64>().ok())
                    .ok_or("No purchase order selected.")?;
                let (title, html) = self.po_print(number)?;
                views::print_page(
                    &html,
                    &title,
                    "Purchase order for the supplier.",
                    false,
                    r#"<button class="btn" type="button" data-action="screen" data-tab="purchases">Close</button>"#,
                )
            }
            "bill" => {
                header = Some(views::Header {
                    title: "New Bill".into(),
                    subtitle: self.bill_subtitle(),
                    actions: None,
                });
                self.render_bill()?
            }
            _ => return Err("Unknown screen.".into()),
        };
        // The questions and dialogs a screen opened over itself.
        let body = if blocked.is_none() && !self.revoked {
            body + &self.bill_question_modal(tab)?
                + &self.payment_modal(tab)
                + &self.po_form_modal(tab)
                + &self.compare_modal(tab)
        } else {
            body
        };
        if let Ok(day) = self.today() {
            self.drawn_today = Some(day);
        }
        if self.message.is_empty()
            && let Some((news, warns)) = self.updates.take_news()
        {
            self.message = news;
            self.warns = warns;
        }
        let said = views::toast(
            &std::mem::take(&mut self.message),
            std::mem::take(&mut self.warns),
        ) + &views::notice(self.awaited_line());
        let account = self
            .session
            .as_ref()
            .map_or(self.account.as_str(), alm_sync::GoTrueSession::email);
        Ok(format!(
            r#"{}{}{}{}{body}"#,
            views::tabs_titled(tab, self.role(), header.as_ref(), waiting.as_deref()),
            views::session_header(
                Some((account, self.role())),
                self.simulated(),
                self.sync.status,
                self.utc_offset_minutes,
                !self.revoked && !self.signed_out(),
            ),
            said,
            self.theme_template(),
        ))
    }
}
