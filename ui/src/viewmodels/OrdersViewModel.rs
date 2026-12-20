use crate::bridge::{Api, AppState, ItemRow, OrderForm, OrderView, OrdersState, SharedString};
use app_core::FieldErrors;
use app_core::dto::{OrderFilter, OrderInput};
use app_core::libraries::{Clock, Money};
use app_core::models::{InvoiceSnapshot, OrderItem, OrderStatus, Totals};
use app_core::services::{
    BatchService, CustomerService, InvoiceService, ItemService, OrderService, TemplateService,
};
use chrono::{Duration as Days, Local};
use std::rc::Rc;

use crate::libraries::{StatusIndex, ViewMapper};
use crate::models::{Ctx, ItemDraft};
use crate::services::{FileService, NavigationService};
use crate::viewmodels::{FormsViewModel, InvoicePreviewViewModel};

const FORM: &str = "order";

pub(crate) struct OrdersViewModel;

impl OrdersViewModel {
    pub(crate) fn init(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let api = ui.global::<Api>();

        let c = ctx.clone();
        api.on_orders_search(move || Self::refresh_list(&c));
        let c = ctx.clone();
        api.on_new_order(move || Self::open_editor(&c, None));
        let c = ctx.clone();
        api.on_edit_order(move |id| Self::open_editor(&c, Some(id as i64)));
        let c = ctx.clone();
        api.on_open_order(move |id| Self::open_view(&c, id as i64));
        let c = ctx.clone();
        api.on_delete_order(move |id| Self::delete_order(&c, id as i64));
        let c = ctx.clone();
        api.on_set_order_status(move |id, status| Self::set_status(&c, id as i64, status.as_str()));

        let c = ctx.clone();
        api.on_order_item_edited(move |i, field, value| {
            Self::item_edited(&c, i as usize, &field, &value)
        });
        let c = ctx.clone();
        api.on_order_add_item(move || {
            c.draft.borrow_mut().items.push(ItemDraft {
                quantity: "1".into(),
                ..Default::default()
            });
            c.ui().global::<OrderForm>().update(|f| {
                f.items.push(ItemRow {
                    quantity: "1".into(),
                    ..Default::default()
                })
            });
            Self::recalc(&c);
        });
        let c = ctx.clone();
        api.on_order_remove_item(move |i| {
            let i = i as usize;
            let form = c.ui().global::<OrderForm>();
            let count = form.read().items.len();
            if i < count && count > 1 {
                c.draft.borrow_mut().items.remove(i);
                form.update(|f| {
                    f.items.remove(i);
                });
                FormsViewModel::clear_prefix(&c, "order.item-");
                Self::recalc(&c);
            }
        });
        let c = ctx.clone();
        api.on_order_recalc(move || Self::recalc(&c));
        api.on_order_customer_chosen(|_| {});
        let c = ctx.clone();
        api.on_order_customer_search(move || Self::load_customer_choices(&c, None));
        let c = ctx.clone();
        api.on_order_item_chosen(move |row, choice| Self::item_chosen(&c, row as usize, choice));
        let c = ctx.clone();
        api.on_order_batch_chosen(move |row, i| Self::batch_chosen(&c, row as usize, i));
        let c = ctx.clone();
        api.on_order_template_chosen(move |i| Self::template_chosen(&c, i));
        let c = ctx.clone();
        api.on_order_save(move || Self::save(&c));
        let c = ctx.clone();
        api.on_order_cancel(move || {
            let id = c.draft.borrow().id;
            match id {
                Some(id) => Self::open_view(&c, id),
                None => NavigationService::navigate(&c, "orders"),
            }
        });

        let c = ctx.clone();
        api.on_generate_invoice(move || Self::generate_invoice(&c));
        let c = ctx.clone();
        api.on_download_version(move |id| Self::download_version(&c, id as i64));
        let c = ctx.clone();
        api.on_open_version(move |id| Self::open_version(&c, id as i64));
    }

    pub(crate) fn refresh_list(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let s = ui.global::<OrdersState>();
        let filter_key = s.get_status_filter().to_string();
        let filter = OrderFilter {
            search: s.get_search().to_string(),
            status: match filter_key.as_str() {
                "overdue" => Some(OrderStatus::Confirmed),
                other => OrderStatus::parse(other),
            },
            ..Default::default()
        };
        let mut list = match ctx.with_conn(|c| OrderService::new(c).list(&filter)) {
            Ok(l) => l,
            Err(e) => return ctx.fail(&e),
        };
        if filter_key == "overdue" {
            let today = Clock::today_string();
            list.retain(|o| o.is_overdue(&today));
        }
        let sym = ctx.symbol();
        let total: i64 = list
            .iter()
            .filter(|o| matches!(o.status, OrderStatus::Confirmed | OrderStatus::Paid))
            .map(|o| o.total_cents)
            .sum();
        s.set_summary(
            format!(
                "{} order{} · {} in sales",
                list.len(),
                if list.len() == 1 { "" } else { "s" },
                Money::format(total, &sym)
            )
            .into(),
        );
        s.set_rows(ViewMapper::model(ViewMapper::order_rows(&list, &sym)));
    }

    pub(crate) fn show_for_customer(ctx: &Rc<Ctx>, name: &str) {
        let ui_ = ctx.ui();
        let s = ui_.global::<OrdersState>();
        s.set_search(name.into());
        s.set_status_filter("all".into());
        NavigationService::navigate(ctx, "orders");
    }

    pub(crate) fn load_customer_choices(ctx: &Ctx, select_id: Option<i64>) {
        let ui_ = ctx.ui();
        let form = ui_.global::<OrderForm>();
        let search = form.get_customer_search().to_string();
        let mut list = ctx
            .with_conn(|c| CustomerService::new(c).list(&search))
            .unwrap_or_default();
        let current = select_id.or_else(|| {
            let idx = form.get_customer_index();
            ctx.customer_ids
                .borrow()
                .get(idx.max(0) as usize)
                .copied()
                .filter(|_| idx >= 0)
        });
        if let Some(id) = current
            && !list.iter().any(|c| c.id == id)
            && let Ok(chosen) = ctx.with_conn(|c| CustomerService::new(c).get(id))
        {
            list.insert(0, chosen);
        }
        let current =
            current.or_else(|| (!search.trim().is_empty() && list.len() == 1).then(|| list[0].id));
        *ctx.customer_ids.borrow_mut() = list.iter().map(|c| c.id).collect();
        form.set_customers(ViewMapper::strings(list.iter().map(|c| {
            if c.phone.is_empty() {
                c.name.clone()
            } else {
                format!("{} · {}", c.name, c.phone)
            }
        })));
        let index = current
            .and_then(|id| list.iter().position(|c| c.id == id))
            .map_or(-1, |i| i as i32);
        form.set_customer_index(index);
    }

    fn open_editor(ctx: &Rc<Ctx>, id: Option<i64>) {
        let ui = ctx.ui();
        let form = ui.global::<OrderForm>();

        let templates = ctx
            .with_conn(|c| TemplateService::new(c).list())
            .unwrap_or_default();
        *ctx.template_ids.borrow_mut() = templates.iter().map(|t| t.id).collect();
        form.set_templates(ViewMapper::strings(templates.iter().map(|t| {
            if t.is_default {
                format!("{} (default)", t.template.name)
            } else {
                t.template.name.clone()
            }
        })));

        let order = match id {
            Some(id) => match ctx.with_conn(|c| OrderService::new(c).get(id)) {
                Ok(o) => Some(o),
                Err(e) => return ctx.fail(&e),
            },
            None => None,
        };

        form.set_customer_index(-1);
        form.set_customer_search(SharedString::new());
        Self::load_customer_choices(ctx, order.as_ref().map(|o| o.customer_id));
        Self::load_item_choices(ctx);

        let template_id = order.as_ref().and_then(|o| o.template_id);
        let t_index = template_id
            .and_then(|tid| templates.iter().position(|t| t.id == tid))
            .or_else(|| templates.iter().position(|t| t.is_default))
            .unwrap_or(0);
        form.set_template_index(t_index as i32);
        let template = templates
            .get(t_index)
            .map(|t| t.template.clone())
            .unwrap_or_default();

        let mut draft = ctx.draft.borrow_mut();
        draft.id = id;
        draft.symbol = template.settings.currency_symbol.clone();
        form.set_tax_label(template.settings.tax_label.as_str().into());
        form.set_error(SharedString::new());
        FormsViewModel::clear(ctx, FORM);

        match &order {
            Some(o) => {
                form.set_id(o.id as i32);
                form.set_title(format!("Edit {}", o.order_no).into());
                form.set_status_index(StatusIndex::of(o.status));
                form.set_order_date(o.order_date.as_str().into());
                form.set_due_date(o.due_date.as_str().into());
                form.set_notes(o.notes.as_str().into());
                form.set_discount(
                    if o.totals.discount_cents > 0 {
                        Money::format_amount(o.totals.discount_cents)
                    } else {
                        String::new()
                    }
                    .into(),
                );
                form.set_tax_rate(Money::format_percent(o.tax_rate).into());
                draft.items = o
                    .items
                    .iter()
                    .map(|i| ItemDraft {
                        description: i.description.clone(),
                        quantity: Money::format_quantity(i.quantity),
                        price: Money::format_amount(i.unit_price_cents).replace(',', ""),
                        item_id: i.item_id,
                        batch_id: i.batch_id,
                        batch_ids: Vec::new(),
                    })
                    .collect();
            }
            None => {
                let today = Local::now().date_naive();
                let due = today + Days::days(template.settings.payment_terms_days as i64);
                form.set_id(0);
                form.set_title("New order".into());
                form.set_status_index(StatusIndex::of(OrderStatus::Draft));
                form.set_order_date(today.format("%Y-%m-%d").to_string().into());
                form.set_due_date(due.format("%Y-%m-%d").to_string().into());
                form.set_notes(SharedString::new());
                form.set_discount(SharedString::new());
                form.set_tax_rate(Money::format_percent(template.settings.default_tax_rate).into());
                draft.items = vec![ItemDraft {
                    quantity: "1".into(),
                    ..Default::default()
                }];
            }
        }

        let order_id = draft.id;
        let rows: Vec<ItemRow> = draft
            .items
            .iter_mut()
            .map(|d| Self::line_row(ctx, d, order_id))
            .collect();
        drop(draft);
        form.set_items(rows);
        Self::recalc(ctx);
        ui.global::<AppState>().set_page("order-edit".into());
    }

    fn item_edited(ctx: &Rc<Ctx>, index: usize, field: &str, value: &str) {
        {
            let mut draft = ctx.draft.borrow_mut();
            let Some(item) = draft.items.get_mut(index) else {
                return;
            };
            match field {
                "description" => item.description = value.to_string(),
                "quantity" => item.quantity = value.to_string(),
                "price" => item.price = value.to_string(),
                _ => return,
            }
        }

        ctx.ui().global::<OrderForm>().update(|f| {
            if let Some(row) = f.items.get_mut(index) {
                match field {
                    "description" => row.description = value.into(),
                    "quantity" => row.quantity = value.into(),
                    _ => row.price = value.into(),
                }
            }
        });
        Self::recalc(ctx);
    }

    fn load_item_choices(ctx: &Ctx) {
        let list = ctx
            .with_conn(|c| ItemService::new(c).list(""))
            .unwrap_or_default();
        *ctx.item_choice_ids.borrow_mut() = list.iter().map(|i| i.id).collect();
        let labels = std::iter::once("Type it in".to_string()).chain(list.iter().map(|i| {
            if i.sku.is_empty() {
                i.name.clone()
            } else {
                format!("{} ({})", i.name, i.sku)
            }
        }));
        ctx.ui()
            .global::<OrderForm>()
            .set_item_choices(ViewMapper::strings(labels));
    }

    fn line_row(ctx: &Ctx, d: &mut ItemDraft, order_id: Option<i64>) -> ItemRow {
        let item = d
            .item_id
            .and_then(|id| ctx.with_conn(|c| ItemService::new(c).get(id)).ok());
        let batches = item
            .as_ref()
            .map(|i| {
                ctx.with_conn(|c| BatchService::new(c).batches(i.id, order_id))
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        d.batch_ids = batches.iter().map(|b| b.id).collect();
        let unit = item.as_ref().map_or("", |i| i.unit.as_str());
        let today = Clock::today_string();
        let batch = d
            .batch_id
            .and_then(|id| batches.iter().find(|b| b.id == id));
        let note = match (&item, batch) {
            (_, Some(b)) if b.available() > 0.0 => format!(
                "{} left in batch {}",
                ViewMapper::quantity_with_unit(b.available(), unit),
                b.batch_no
            ),
            (_, Some(b)) => format!("Batch {} has none left", b.batch_no),
            (Some(_), None) if !batches.is_empty() => "Choose a batch".to_string(),
            (Some(_), None) => "Stock isn't tracked for this item".to_string(),
            (None, _) => String::new(),
        };
        let item_index = d
            .item_id
            .and_then(|id| ctx.item_choice_ids.borrow().iter().position(|x| *x == id))
            .map_or(0, |i| i as i32 + 1);
        ItemRow {
            description: d.description.as_str().into(),
            quantity: d.quantity.as_str().into(),
            price: d.price.as_str().into(),
            amount: SharedString::new(),
            item_index,
            has_batches: !batches.is_empty(),
            batch_choices: ViewMapper::strings(
                batches
                    .iter()
                    .map(|b| ViewMapper::batch_choice(b, unit, &today)),
            ),
            batch_index: batch
                .and_then(|b| batches.iter().position(|x| x.id == b.id))
                .map_or(-1, |i| i as i32),
            note: note.into(),
            pick: 0,
        }
    }

    fn replace_line(ctx: &Rc<Ctx>, row: usize, mut new: ItemRow) {
        let form = ctx.ui().global::<OrderForm>();
        let Some(old) = form.read().items.get(row).cloned() else {
            return;
        };
        new.pick = old.pick + 1;
        new.amount = old.amount;
        form.update(|f| f.items[row] = new);
        FormsViewModel::clear_prefix(ctx, &format!("order.item-{row}-"));
        Self::recalc(ctx);
    }

    fn item_chosen(ctx: &Rc<Ctx>, row: usize, choice: i32) {
        let item_id = usize::try_from(choice - 1)
            .ok()
            .and_then(|i| ctx.item_choice_ids.borrow().get(i).copied());
        let item = item_id.and_then(|id| ctx.with_conn(|c| ItemService::new(c).get(id)).ok());
        let new = {
            let mut draft = ctx.draft.borrow_mut();
            let order_id = draft.id;
            let Some(d) = draft.items.get_mut(row) else {
                return;
            };
            d.item_id = item.as_ref().map(|i| i.id);
            d.batch_id = None;
            if let Some(item) = &item {
                let batches = ctx
                    .with_conn(|c| BatchService::new(c).batches(item.id, order_id))
                    .unwrap_or_default();
                let first = BatchService::default_batch(&batches, &Clock::today_string());
                d.batch_id = first.map(|b| b.id);
                d.description = item.name.clone();
                let price = first.map_or(item.price_cents, |b| b.price_cents);
                d.price = Money::format_amount(price).replace(',', "");
            }
            Self::line_row(ctx, d, order_id)
        };
        Self::replace_line(ctx, row, new);
    }

    fn batch_chosen(ctx: &Rc<Ctx>, row: usize, index: i32) {
        let new = {
            let mut draft = ctx.draft.borrow_mut();
            let order_id = draft.id;
            let Some(d) = draft.items.get_mut(row) else {
                return;
            };
            let Some(id) = d.batch_ids.get(index.max(0) as usize).copied() else {
                return;
            };
            d.batch_id = Some(id);
            if let Ok(b) = ctx.with_conn(|c| BatchService::new(c).get(id, order_id)) {
                d.price = Money::format_amount(b.price_cents).replace(',', "");
            }
            Self::line_row(ctx, d, order_id)
        };
        Self::replace_line(ctx, row, new);
    }

    fn draft_items(ctx: &Ctx) -> Vec<OrderItem> {
        ctx.draft
            .borrow()
            .items
            .iter()
            .map(|d| OrderItem {
                description: d.description.clone(),
                quantity: Money::parse_quantity(&d.quantity).unwrap_or(0.0),
                unit_price_cents: Money::parse(&d.price).unwrap_or(0),
                ..Default::default()
            })
            .collect()
    }

    fn recalc(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let form = ui_.global::<OrderForm>();
        let sym = ctx.draft.borrow().symbol.clone();
        let items = Self::draft_items(ctx);
        let amounts: Vec<SharedString> = items
            .iter()
            .map(|item| Money::format(item.line_total_cents(), &sym))
            .collect();
        let stale = form
            .read()
            .items
            .iter()
            .zip(&amounts)
            .any(|(row, amount)| row.amount != *amount);
        if stale {
            form.update(|f| {
                for (row, amount) in f.items.iter_mut().zip(amounts) {
                    row.amount = amount;
                }
            });
        }
        let discount = Money::parse(&form.get_discount()).unwrap_or(0);
        let tax_rate = Money::parse_percent(&form.get_tax_rate()).unwrap_or(0.0);
        let t = Totals::compute(&items, discount, tax_rate);
        form.set_subtotal(Money::format(t.subtotal_cents, &sym).into());
        form.set_discount_total(
            if t.discount_cents > 0 {
                format!("-{}", Money::format(t.discount_cents, &sym))
            } else {
                Money::format(0, &sym)
            }
            .into(),
        );
        form.set_tax_total(Money::format(t.tax_cents, &sym).into());
        form.set_total(Money::format(t.total_cents, &sym).into());
    }

    fn template_chosen(ctx: &Rc<Ctx>, index: i32) {
        let Some(id) = ctx
            .template_ids
            .borrow()
            .get(index.max(0) as usize)
            .copied()
        else {
            return;
        };
        let Ok(t) = ctx.with_conn(|c| TemplateService::new(c).get(id)) else {
            return;
        };
        let ui_ = ctx.ui();
        let form = ui_.global::<OrderForm>();
        let s = &t.template.settings;
        ctx.draft.borrow_mut().symbol = s.currency_symbol.clone();
        form.set_tax_label(s.tax_label.as_str().into());
        if form.get_id() == 0 {
            form.set_tax_rate(Money::format_percent(s.default_tax_rate).into());
            if let Ok(date) = Clock::parse_date(&form.get_order_date(), "Order date") {
                let due = date + Days::days(s.payment_terms_days as i64);
                form.set_due_date(due.format("%Y-%m-%d").to_string().into());
            }
        }
        Self::recalc(ctx);
    }

    fn build_input(ctx: &Ctx) -> app_core::Result<(OrderInput, Vec<usize>)> {
        let ui_ = ctx.ui();
        let form = ui_.global::<OrderForm>();
        let mut errors = FieldErrors::default();
        let customer_id = ctx
            .customer_ids
            .borrow()
            .get(form.get_customer_index().max(0) as usize)
            .copied()
            .filter(|_| form.get_customer_index() >= 0);
        if customer_id.is_none() {
            errors.add("customer", "Choose a customer for this order.");
        }
        let template_id = ctx
            .template_ids
            .borrow()
            .get(form.get_template_index().max(0) as usize)
            .copied();

        let mut items = Vec::new();
        let mut rows = Vec::new();
        let draft = ctx.draft.borrow();
        for (i, d) in draft.items.iter().enumerate() {
            let blank =
                d.description.trim().is_empty() && d.price.trim().is_empty() && d.item_id.is_none();
            if blank && draft.items.len() > 1 {
                continue;
            }
            let quantity = errors.check(
                &format!("item-{i}-quantity"),
                Money::parse_quantity(&d.quantity),
            );
            let price = errors.check(&format!("item-{i}-price"), Money::parse(&d.price));
            rows.push(i);
            items.push(OrderItem {
                description: d.description.trim().to_string(),
                quantity: quantity.unwrap_or(1.0),
                unit_price_cents: price.unwrap_or(0),
                item_id: d.item_id,
                batch_id: d.batch_id,
            });
        }
        drop(draft);

        let input = OrderInput {
            customer_id: customer_id.unwrap_or(0),
            template_id,
            status: StatusIndex::status(form.get_status_index()),
            order_date: form.get_order_date().to_string(),
            due_date: form.get_due_date().to_string(),
            notes: form.get_notes().to_string(),
            discount_cents: errors
                .check("discount", Money::parse(&form.get_discount()))
                .unwrap_or(0),
            tax_rate: errors
                .check("tax-rate", Money::parse_percent(&form.get_tax_rate()))
                .unwrap_or(0.0),
            items,
        };
        if let Err(e) = input.validate() {
            errors.extend_from(e, |key| Self::screen_item_key(key, &rows));
        }
        errors.finish()?;
        Ok((input, rows))
    }

    fn screen_item_key(key: &str, rows: &[usize]) -> String {
        let renumbered = key.strip_prefix("item-").and_then(|rest| {
            let (n, field) = rest.split_once('-')?;
            let row = rows.get(n.parse::<usize>().ok()?)?;
            Some(format!("item-{row}-{field}"))
        });
        renumbered.unwrap_or_else(|| key.to_string())
    }

    fn save(ctx: &Rc<Ctx>) {
        let ui_ = ctx.ui();
        let form = ui_.global::<OrderForm>();
        let id = ctx.draft.borrow().id;
        let result = Self::build_input(ctx).and_then(|(input, rows)| {
            ctx.with_conn(|c| match id {
                Some(id) => OrderService::new(c).update(id, &input).map(|_| id),
                None => OrderService::new(c).create(&input),
            })
            .map_err(|e| match e {
                app_core::CoreError::Fields(_) => {
                    let mut errors = FieldErrors::default();
                    errors.extend_from(e, |key| Self::screen_item_key(key, &rows));
                    errors.finish().unwrap_err()
                }
                other => other,
            })
        });
        match result {
            Ok(saved_id) => {
                form.set_error(SharedString::new());
                FormsViewModel::clear(ctx, FORM);
                ctx.success(if id.is_some() {
                    "Order updated"
                } else {
                    "Order created"
                });
                Self::open_view(ctx, saved_id);
            }
            Err(e) => form.set_error(FormsViewModel::show(ctx, FORM, &e).into()),
        }
    }

    pub(crate) fn open_view(ctx: &Rc<Ctx>, id: i64) {
        let order = match ctx.with_conn(|c| OrderService::new(c).get(id)) {
            Ok(o) => o,
            Err(e) => return ctx.fail(&e),
        };
        let template = ctx
            .with_conn(|c| match order.template_id {
                Some(tid) => TemplateService::new(c).get(tid),
                None => TemplateService::new(c).get_default(),
            })
            .map(|t| t.template)
            .unwrap_or_default();
        let customer = ctx
            .with_conn(|c| CustomerService::new(c).get(order.customer_id))
            .ok();
        let sym = template.settings.currency_symbol.clone();
        let money = |c: i64| Money::format(c, &sym);

        let ui = ctx.ui();
        let v = ui.global::<OrderView>();
        v.set_id(order.id as i32);
        v.set_order_no(order.order_no.as_str().into());
        v.set_status(order.status.as_str().into());
        v.set_status_label(order.status.label().into());
        v.set_overdue(
            order.status == OrderStatus::Confirmed && order.due_date < Clock::today_string(),
        );
        v.set_customer(order.customer_name.as_str().into());
        v.set_customer_contact(
            customer
                .map(|c| if c.email.is_empty() { c.phone } else { c.email })
                .unwrap_or_default()
                .into(),
        );
        v.set_date(order.order_date.as_str().into());
        v.set_due(order.due_date.as_str().into());
        v.set_template_name(template.name.as_str().into());
        v.set_items(ViewMapper::model(
            order
                .items
                .iter()
                .map(|i| ItemRow {
                    description: i.description.as_str().into(),
                    quantity: Money::format_quantity(i.quantity).into(),
                    price: money(i.unit_price_cents).into(),
                    amount: money(i.line_total_cents()).into(),
                    note: i
                        .batch_id
                        .and_then(|b| ctx.with_conn(|c| BatchService::new(c).get(b, None)).ok())
                        .map(|b| format!("Batch {}", b.batch_no))
                        .unwrap_or_default()
                        .into(),
                    ..Default::default()
                })
                .collect(),
        ));
        v.set_subtotal(money(order.totals.subtotal_cents).into());
        v.set_has_discount(order.totals.discount_cents > 0);
        v.set_discount(format!("-{}", money(order.totals.discount_cents)).into());
        v.set_tax_label(
            format!(
                "{} ({}%)",
                template.settings.tax_label,
                Money::format_percent(order.tax_rate)
            )
            .into(),
        );
        v.set_tax(money(order.totals.tax_cents).into());
        v.set_total(money(order.totals.total_cents).into());
        v.set_notes(order.notes.as_str().into());
        v.set_invoice_no(order.invoice_no.clone().unwrap_or_default().into());
        let versions = order
            .invoice_id
            .map(|iid| {
                ctx.with_conn(|c| InvoiceService::new(c).versions(iid))
                    .unwrap_or_default()
            })
            .unwrap_or_default();
        v.set_versions(ViewMapper::model(ViewMapper::version_rows(&versions, &sym)));
        ui.global::<AppState>().set_page("order-view".into());
    }

    fn set_status(ctx: &Rc<Ctx>, id: i64, status: &str) {
        let Some(status) = OrderStatus::parse(status) else {
            return;
        };
        let apply = move |c: &Rc<Ctx>| match c
            .with_conn(|conn| OrderService::new(conn).set_status(id, status))
        {
            Ok(()) => {
                c.success(format!("Order marked as {}", status.label().to_lowercase()));
                Self::open_view(c, id);
            }
            Err(e) => c.fail(&e),
        };
        if status == OrderStatus::Cancelled {
            ctx.confirm(
            "Cancel this order?",
            "Cancelled orders are excluded from sales and can't be invoiced. You can reopen it later.",
            "Cancel order",
            true,
            apply,
        );
        } else {
            apply(ctx);
        }
    }

    fn delete_order(ctx: &Rc<Ctx>, id: i64) {
        ctx.confirm(
            "Delete this order?",
            "This permanently removes the order and its items. This can't be undone.",
            "Delete",
            true,
            move |c| match c.with_conn(|conn| OrderService::new(conn).delete(id)) {
                Ok(()) => {
                    c.success("Order deleted");
                    NavigationService::navigate(c, "orders");
                }
                Err(e) => c.fail(&e),
            },
        );
    }

    fn generate_invoice(ctx: &Rc<Ctx>) {
        let ui = ctx.ui();
        let v = ui.global::<OrderView>();
        let order_id = v.get_id() as i64;
        let note = v.get_version_note().to_string();
        match ctx.with_conn(|c| InvoiceService::new(c).generate(order_id, &note)) {
            Ok(generated) => {
                v.set_generate_visible(false);
                Self::open_view(ctx, order_id);
                let snap = &generated.snapshot;
                ctx.success(format!(
                    "{} version {} created",
                    snap.invoice_no, snap.version
                ));
                if ctx.platform.mobile {
                    InvoicePreviewViewModel::show(ctx, snap, generated.version_id);
                } else {
                    Self::save_snapshot(ctx, snap);
                }
            }
            Err(e) => {
                v.set_generate_visible(false);
                ctx.fail(&e);
            }
        }
    }

    fn save_snapshot(ctx: &Rc<Ctx>, snap: &InvoiceSnapshot) {
        let bytes = match InvoiceService::render_pdf(snap) {
            Ok(b) => b,
            Err(e) => return ctx.fail(&e),
        };
        FileService::save_as(
            ctx,
            "Save invoice PDF",
            &snap.file_name(),
            ("PDF document", &["pdf"]),
            "application/pdf",
            &bytes,
        );
    }

    pub(crate) fn download_version(ctx: &Rc<Ctx>, version_id: i64) {
        match ctx.with_conn(|c| InvoiceService::new(c).load_version(version_id)) {
            Ok(snap) => Self::save_snapshot(ctx, &snap),
            Err(e) => ctx.fail(&e),
        }
    }

    pub(crate) fn open_version(ctx: &Rc<Ctx>, version_id: i64) {
        if ctx.platform.mobile {
            match ctx.with_conn(|c| InvoiceService::new(c).load_version(version_id)) {
                Ok(snap) => InvoicePreviewViewModel::show(ctx, &snap, version_id),
                Err(e) => ctx.fail(&e),
            }
            return;
        }
        let result = ctx
            .with_conn(|c| InvoiceService::new(c).load_version(version_id))
            .and_then(|snap| InvoiceService::render_pdf(&snap).map(|b| (snap, b)));
        match result {
            Ok((snap, bytes)) => FileService::preview(ctx, &snap.file_name(), &bytes),
            Err(e) => ctx.fail(&e),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::OrdersViewModel;

    #[test]
    fn item_keys_follow_the_rows_on_screen() {
        let rows = [0, 2, 4];
        assert_eq!(
            OrdersViewModel::screen_item_key("item-1-quantity", &rows),
            "item-2-quantity"
        );
        assert_eq!(
            OrdersViewModel::screen_item_key("item-2-price", &rows),
            "item-4-price"
        );
        assert_eq!(
            OrdersViewModel::screen_item_key("discount", &rows),
            "discount"
        );
    }
}
