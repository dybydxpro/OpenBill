//! Items: the catalogue list, the item editor and its stock batches.

use app_core::db::today_string;
use app_core::item_service::{self, BatchInput, Item, ItemInput};
use app_core::money::{format_amount, format_quantity, parse_money, parse_quantity};
use app_core::{CoreError, FieldErrors, logo_service};
use slint::{ComponentHandle, SharedString};
use std::rc::Rc;

use crate::convert::{batch_row, catalog_row, logo_image, model, quantity_with_unit};
use crate::ctx::Ctx;
use crate::{Api, AppState, ItemForm, ItemsState, files, forms, nav};

pub fn init(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let api = ui.global::<Api>();

    let c = ctx.clone();
    api.on_items_search(move || refresh(&c));
    let c = ctx.clone();
    api.on_new_item(move || open_editor(&c, None));
    let c = ctx.clone();
    api.on_edit_item(move |id| open_editor(&c, Some(id as i64)));
    let c = ctx.clone();
    api.on_delete_item(move |id| delete_item(&c, id as i64));
    let c = ctx.clone();
    api.on_item_save(move || save(&c));
    let c = ctx.clone();
    api.on_item_back(move || nav::navigate(&c, "items"));
    let c = ctx.clone();
    api.on_item_pick_image(move || pick_image(&c));
    let c = ctx.clone();
    api.on_item_remove_image(move || {
        c.item_image.borrow_mut().clear();
        show_image(&c, "");
    });

    let c = ctx.clone();
    api.on_new_batch(move || open_batch(&c, None));
    let c = ctx.clone();
    api.on_edit_batch(move |id| open_batch(&c, Some(id as i64)));
    let c = ctx.clone();
    api.on_delete_batch(move |id| delete_batch(&c, id as i64));
    let c = ctx.clone();
    api.on_batch_save(move || save_batch(&c));
    let c = ctx.clone();
    api.on_batch_cancel(move || c.ui().global::<ItemForm>().set_batch_visible(false));
}

pub fn refresh(ctx: &Rc<Ctx>) {
    let ui_ = ctx.ui();
    let s = ui_.global::<ItemsState>();
    let search = s.get_search().to_string();
    match ctx.with_conn(|c| item_service::list(c, &search)) {
        Ok(list) => {
            let sym = ctx.symbol();
            s.set_rows(model(list.iter().map(|i| catalog_row(i, &sym)).collect()));
        }
        Err(e) => ctx.fail(&e),
    }
}

// ---------------------------------------------------------------------------
// Item editor
// ---------------------------------------------------------------------------

/// Prefix of the item form's field keys (`item.name`, ...).
const FORM: &str = "item";
/// Prefix of the batch dialog's field keys (`batch.quantity`, ...).
const BATCH_FORM: &str = "batch";

fn open_editor(ctx: &Rc<Ctx>, id: Option<i64>) {
    let item = match id {
        Some(id) => match ctx.with_conn(|c| item_service::get(c, id)) {
            Ok(i) => Some(i),
            Err(e) => return ctx.fail(&e),
        },
        None => None,
    };
    let ui = ctx.ui();
    let f = ui.global::<ItemForm>();
    let text = |get: fn(&Item) -> &str| -> SharedString { item.as_ref().map_or("", get).into() };
    f.set_name(text(|i| &i.name));
    f.set_sku(text(|i| &i.sku));
    f.set_unit(text(|i| &i.unit));
    f.set_notes(text(|i| &i.notes));
    f.set_price(
        item.as_ref()
            .filter(|i| i.price_cents > 0)
            .map(|i| format_amount(i.price_cents).replace(',', ""))
            .unwrap_or_default()
            .into(),
    );
    let image = item.as_ref().map(|i| i.image.clone()).unwrap_or_default();
    show_image(ctx, &image);
    *ctx.item_image.borrow_mut() = image;
    f.set_error(SharedString::new());
    forms::clear(ctx, FORM);
    show_saved(ctx, item.as_ref());
    ui.global::<AppState>().set_page("item-edit".into());
}

/// Title, id, stock summary and batches of the saved item (`None`: a new one).
fn show_saved(ctx: &Ctx, item: Option<&Item>) {
    let ui = ctx.ui();
    let f = ui.global::<ItemForm>();
    f.set_id(item.map_or(0, |i| i.id as i32));
    f.set_title(item.map_or("New item".into(), |i| i.name.as_str().into()));
    let Some(item) = item else {
        f.set_batches(model(Vec::new()));
        f.set_stock_summary(SharedString::new());
        return;
    };
    let batches = ctx
        .with_conn(|c| item_service::batches(c, item.id, None))
        .unwrap_or_default();
    let sym = ctx.symbol();
    let today = today_string();
    f.set_batches(model(
        batches
            .iter()
            .map(|b| batch_row(b, &item.unit, &sym, &today))
            .collect(),
    ));
    f.set_stock_summary(
        if batches.is_empty() {
            "No batches: stock isn't tracked.".to_string()
        } else {
            format!(
                "{} in stock across {} batch{}",
                quantity_with_unit(item.stock.max(0.0), &item.unit),
                batches.len(),
                if batches.len() == 1 { "" } else { "es" }
            )
        }
        .into(),
    );
}

fn show_image(ctx: &Ctx, stored: &str) {
    let ui = ctx.ui();
    let f = ui.global::<ItemForm>();
    match logo_image(stored) {
        Some(img) => {
            f.set_image(img);
            f.set_has_image(true);
        }
        None => {
            f.set_image(Default::default());
            f.set_has_image(false);
        }
    }
}

fn pick_image(ctx: &Rc<Ctx>) {
    files::pick_image(ctx, "Choose a picture", |ctx, path| {
        let result = std::fs::read(&path)
            .map_err(CoreError::from)
            .and_then(|bytes| logo_service::from_file_bytes(&bytes));
        match result {
            Ok(stored) => {
                show_image(ctx, &stored);
                *ctx.item_image.borrow_mut() = stored;
            }
            Err(e) => ctx.fail(&e),
        }
    });
}

fn save(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let f = ui.global::<ItemForm>();
    let mut errors = FieldErrors::default();
    let input = ItemInput {
        name: f.get_name().to_string(),
        sku: f.get_sku().to_string(),
        unit: f.get_unit().to_string(),
        price_cents: errors.check("price", parse_money(&f.get_price())).unwrap_or(0),
        image: ctx.item_image.borrow().clone(),
        notes: f.get_notes().to_string(),
    };
    let id = f.get_id() as i64;
    let result = (|| {
        if let Err(e) = input.validate() {
            errors.extend_from(e, str::to_string);
        }
        errors.finish()?;
        ctx.with_conn(|c| {
            if id == 0 {
                item_service::create(c, &input)
            } else {
                item_service::update(c, id, &input).map(|_| id)
            }
        })
    })();
    match result.and_then(|id| ctx.with_conn(|c| item_service::get(c, id))) {
        Ok(item) => {
            f.set_error(SharedString::new());
            forms::clear(ctx, FORM);
            ctx.success(if id == 0 {
                "Item added. You can now add its stock batches."
            } else {
                "Item saved"
            });
            show_saved(ctx, Some(&item));
        }
        Err(e) => f.set_error(forms::show(ctx, FORM, &e).into()),
    }
}

fn delete_item(ctx: &Rc<Ctx>, id: i64) {
    let name = ctx
        .with_conn(|c| item_service::get(c, id))
        .map(|i| i.name)
        .unwrap_or_default();
    ctx.confirm(
        &format!("Delete {name}?"),
        "The item and its batches will be removed permanently. Items that appear on orders can't be deleted.",
        "Delete",
        true,
        move |c| match c.with_conn(|conn| item_service::delete(conn, id)) {
            Ok(()) => {
                c.success("Item deleted");
                refresh(c);
            }
            Err(e) => c.fail(&e),
        },
    );
}

// ---------------------------------------------------------------------------
// Batches
// ---------------------------------------------------------------------------

fn open_batch(ctx: &Rc<Ctx>, id: Option<i64>) {
    let ui = ctx.ui();
    let f = ui.global::<ItemForm>();
    let batch = match id {
        Some(id) => match ctx.with_conn(|c| item_service::get_batch(c, id, None)) {
            Ok(b) => Some(b),
            Err(e) => return ctx.fail(&e),
        },
        None => None,
    };
    let money = |cents: i64| -> SharedString { format_amount(cents).replace(',', "").into() };
    match &batch {
        Some(b) => {
            f.set_batch_no(b.batch_no.as_str().into());
            f.set_received(b.received_date.as_str().into());
            f.set_expiry(b.expiry_date.as_str().into());
            f.set_cost(money(b.cost_cents));
            f.set_batch_price(money(b.price_cents));
            f.set_quantity(format_quantity(b.quantity).into());
        }
        None => {
            // A new delivery: today, at the item's usual price.
            let price = parse_money(&f.get_price()).unwrap_or(0);
            f.set_batch_no(SharedString::new());
            f.set_received(today_string().into());
            f.set_expiry(SharedString::new());
            f.set_cost(SharedString::new());
            f.set_batch_price(if price > 0 { money(price) } else { SharedString::new() });
            f.set_quantity(SharedString::new());
        }
    }
    f.set_batch_id(id.unwrap_or(0) as i32);
    f.set_batch_error(SharedString::new());
    forms::clear(ctx, BATCH_FORM);
    f.set_batch_visible(true);
}

fn save_batch(ctx: &Rc<Ctx>) {
    let ui = ctx.ui();
    let f = ui.global::<ItemForm>();
    let mut errors = FieldErrors::default();
    let quantity = f.get_quantity();
    let input = BatchInput {
        batch_no: f.get_batch_no().to_string(),
        received_date: f.get_received().to_string(),
        expiry_date: f.get_expiry().to_string(),
        cost_cents: errors.check("cost", parse_money(&f.get_cost())).unwrap_or(0),
        price_cents: errors
            .check("price", parse_money(&f.get_batch_price()))
            .unwrap_or(0),
        quantity: if quantity.trim().is_empty() {
            0.0 // reported by validate()
        } else {
            errors.check("quantity", parse_quantity(&quantity)).unwrap_or(1.0)
        },
    };
    let item_id = f.get_id() as i64;
    let batch_id = f.get_batch_id() as i64;
    let result = (|| {
        if let Err(e) = input.validate() {
            errors.extend_from(e, str::to_string);
        }
        errors.finish()?;
        ctx.with_conn(|c| {
            if batch_id == 0 {
                item_service::add_batch(c, item_id, &input).map(|_| ())
            } else {
                item_service::update_batch(c, batch_id, &input)
            }
        })
    })();
    match result {
        Ok(()) => {
            f.set_batch_visible(false);
            forms::clear(ctx, BATCH_FORM);
            ctx.success(if batch_id == 0 { "Batch added" } else { "Batch saved" });
            reload_batches(ctx, item_id);
        }
        Err(e) => f.set_batch_error(forms::show(ctx, BATCH_FORM, &e).into()),
    }
}

fn delete_batch(ctx: &Rc<Ctx>, id: i64) {
    let item_id = ctx.ui().global::<ItemForm>().get_id() as i64;
    let name = ctx
        .with_conn(|c| item_service::get_batch(c, id, None))
        .map(|b| b.batch_no)
        .unwrap_or_default();
    ctx.confirm(
        &format!("Delete batch {name}?"),
        "Its stock will be removed. Batches that appear on orders can't be deleted.",
        "Delete",
        true,
        move |c| match c.with_conn(|conn| item_service::delete_batch(conn, id)) {
            Ok(()) => {
                c.success("Batch deleted");
                reload_batches(c, item_id);
            }
            Err(e) => c.fail(&e),
        },
    );
}

fn reload_batches(ctx: &Ctx, item_id: i64) {
    if let Ok(item) = ctx.with_conn(|c| item_service::get(c, item_id)) {
        show_saved(ctx, Some(&item));
    }
}
