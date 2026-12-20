use super::rows::*;
use super::{Color, Image, ModelRc, SharedString, callbacks, global};

fn s(v: &str) -> SharedString {
    v.to_string()
}

fn list(v: &[&str]) -> ModelRc<SharedString> {
    v.iter().map(|x| x.to_string()).collect()
}

global! {
    pub struct AppState {

        screen: SharedString = s("auth"),

        page: SharedString = s("dashboard"),
        business_name: SharedString = s("OpenBill"),

        mobile: bool = false,

        export_folder: SharedString = String::new(),

        more_open: bool = false,
        toast_visible: bool = false,
        toast_text: SharedString = String::new(),

        toast_kind: SharedString = s("info"),
        confirm_visible: bool = false,
        confirm_title: SharedString = String::new(),
        confirm_message: SharedString = String::new(),
        confirm_action_label: SharedString = s("Confirm"),
        confirm_danger: bool = false,
    }
}

global! {
    pub struct Theme {

        mode: SharedString = s("system"),
    }
}

global! {
    pub struct AuthState {

        mode: SharedString = s("login"),
        biometric_ready: bool = false,
        biometric_busy: bool = false,
        pin_len: i32 = 0,
        pin_digits: ModelRc<SharedString> = list(&["", "", "", "", "", ""]),
        show_pin: bool = false,
        error: SharedString = String::new(),
        busy: bool = false,
        shake: bool = false,
        recovery_key: SharedString = String::new(),
        key_saved: bool = false,
        key_input: SharedString = String::new(),
    }
}

global! {
    pub struct DashboardState {
        greeting: SharedString = s("Welcome back"),
        today: SharedString = String::new(),
        kpis: ModelRc<Kpi> = Vec::new(),
        monthly: ModelRc<Bar> = Vec::new(),
        monthly_total: SharedString = String::new(),
        statuses: ModelRc<NameTotal> = Vec::new(),
        recent: ModelRc<OrderRow> = Vec::new(),
        empty: bool = true,
    }
}

global! {
    pub struct OrdersState {
        search: SharedString = String::new(),
        status_filter: SharedString = s("all"),
        rows: ModelRc<OrderRow> = Vec::new(),
        summary: SharedString = String::new(),
    }
}

global! {
    pub struct OrderForm {
        id: i32 = 0,
        title: SharedString = s("New order"),
        customers: ModelRc<SharedString> = Vec::new(),
        customer_index: i32 = -1,

        customer_search: SharedString = String::new(),

        item_choices: ModelRc<SharedString> = list(&["Type it in"]),
        templates: ModelRc<SharedString> = Vec::new(),
        template_index: i32 = 0,
        statuses: ModelRc<SharedString> = list(&["Draft", "Unpaid", "Paid", "Cancelled"]),
        status_index: i32 = 0,
        order_date: SharedString = String::new(),
        due_date: SharedString = String::new(),
        notes: SharedString = String::new(),
        discount: SharedString = String::new(),
        tax_rate: SharedString = String::new(),
        items: ModelRc<ItemRow> = Vec::new(),
        subtotal: SharedString = String::new(),
        discount_total: SharedString = String::new(),
        tax_total: SharedString = String::new(),
        total: SharedString = String::new(),
        tax_label: SharedString = s("Tax"),
        error: SharedString = String::new(),
    }
}

global! {
    pub struct OrderView {
        id: i32 = 0,
        order_no: SharedString = String::new(),
        status: SharedString = String::new(),
        status_label: SharedString = String::new(),
        overdue: bool = false,
        customer: SharedString = String::new(),
        customer_contact: SharedString = String::new(),
        date: SharedString = String::new(),
        due: SharedString = String::new(),
        template_name: SharedString = String::new(),
        items: ModelRc<ItemRow> = Vec::new(),
        subtotal: SharedString = String::new(),
        discount: SharedString = String::new(),
        has_discount: bool = false,
        tax_label: SharedString = String::new(),
        tax: SharedString = String::new(),
        total: SharedString = String::new(),
        notes: SharedString = String::new(),
        invoice_no: SharedString = String::new(),
        versions: ModelRc<VersionRow> = Vec::new(),
        version_note: SharedString = String::new(),
        generate_visible: bool = false,
    }
}

global! {
    pub struct InvoicesState {
        search: SharedString = String::new(),
        rows: ModelRc<InvoiceRow> = Vec::new(),
    }
}

global! {
    pub struct CustomersState {
        search: SharedString = String::new(),
        rows: ModelRc<CustomerRow> = Vec::new(),
        dialog_visible: bool = false,
        from_order: bool = false,
        edit_id: i32 = 0,
        name: SharedString = String::new(),
        email: SharedString = String::new(),
        phone: SharedString = String::new(),
        address: SharedString = String::new(),
        error: SharedString = String::new(),
    }
}

global! {
    pub struct ItemsState {
        search: SharedString = String::new(),
        rows: ModelRc<CatalogRow> = Vec::new(),
    }
}

global! {
    pub struct ItemForm {
        id: i32 = 0,
        title: SharedString = s("New item"),
        name: SharedString = String::new(),
        sku: SharedString = String::new(),
        unit: SharedString = String::new(),
        price: SharedString = String::new(),
        notes: SharedString = String::new(),
        image: Image = String::new(),
        has_image: bool = false,
        error: SharedString = String::new(),
        batches: ModelRc<BatchRow> = Vec::new(),
        stock_summary: SharedString = String::new(),
        batch_visible: bool = false,
        batch_id: i32 = 0,
        batch_no: SharedString = String::new(),
        received: SharedString = String::new(),
        expiry: SharedString = String::new(),
        cost: SharedString = String::new(),
        batch_price: SharedString = String::new(),
        quantity: SharedString = String::new(),
        batch_error: SharedString = String::new(),
    }
}

global! {
    pub struct TemplatesState {
        rows: ModelRc<TemplateRow> = Vec::new(),
    }
}

global! {
    pub struct TemplateForm {
        id: i32 = 0,

        tab: SharedString = s("form"),
        name: SharedString = String::new(),
        business_name: SharedString = String::new(),
        address: SharedString = String::new(),
        phone: SharedString = String::new(),
        email: SharedString = String::new(),
        website: SharedString = String::new(),
        tax_id: SharedString = String::new(),
        logo: Image = String::new(),
        has_logo: bool = false,
        title: SharedString = String::new(),
        currency_code: SharedString = String::new(),
        currency_symbol: SharedString = String::new(),
        prefix: SharedString = String::new(),
        tax_label: SharedString = String::new(),
        tax_rate: SharedString = String::new(),
        terms_days: SharedString = String::new(),
        accent: SharedString = String::new(),
        accent_preview: Color = s("#171717"),
        notes: SharedString = String::new(),
        terms: SharedString = String::new(),
        payment: SharedString = String::new(),
        xml: SharedString = String::new(),
        error: SharedString = String::new(),
    }
}

global! {
    pub struct ReportsState {
        from: SharedString = String::new(),
        to: SharedString = String::new(),
        statuses: ModelRc<SharedString> = list(&["All statuses", "Draft", "Unpaid", "Paid", "Cancelled"]),
        status_index: i32 = 0,
        customers: ModelRc<SharedString> = list(&["All customers"]),
        customer_index: i32 = 0,
        kpis: ModelRc<Kpi> = Vec::new(),
        kpis_2: ModelRc<Kpi> = Vec::new(),
        by_customer: ModelRc<NameTotal> = Vec::new(),
        by_month: ModelRc<Bar> = Vec::new(),
        rows: ModelRc<OrderRow> = Vec::new(),
        error: SharedString = String::new(),
        range_label: SharedString = String::new(),
    }
}

global! {
    pub struct SettingsState {
        data_dir: SharedString = String::new(),
        stats: SharedString = String::new(),
        last_backup: SharedString = s("Never"),
        current_pin: SharedString = String::new(),
        new_pin: SharedString = String::new(),
        confirm_pin: SharedString = String::new(),
        pin_error: SharedString = String::new(),
        key_pin: SharedString = String::new(),
        key_error: SharedString = String::new(),
        new_key: SharedString = String::new(),
        biometric_supported: bool = false,
        biometric_available: bool = false,
        biometric_enabled: bool = false,
    }
}

global! {

    pub struct Forms {

        errors_version: i32 = 0,

        focus_key: SharedString = String::new(),
        focus_version: i32 = 0,

        dialog_open: bool = false,
    }
}

global! {

    pub struct FilePicker {
        visible: bool = false,
        title: SharedString = String::new(),
        files: ModelRc<FileRow> = Vec::new(),
        empty_text: SharedString = String::new(),
        location: SharedString = String::new(),
        can_up: bool = false,
        places: ModelRc<SharedString> = Vec::new(),
        place: i32 = -1,
        choose_folder: bool = false,
    }
}

global! {

    pub struct InvoiceDoc {
        visible: bool = false,
        version_id: i32 = 0,
        accent: Color = s("#171717"),
        logo: Image = String::new(),
        has_logo: bool = false,
        business_name: SharedString = String::new(),
        business_details: SharedString = String::new(),
        title: SharedString = String::new(),
        meta_labels: ModelRc<SharedString> = Vec::new(),
        meta_values: ModelRc<SharedString> = Vec::new(),
        paid: bool = false,
        customer_name: SharedString = String::new(),
        customer_details: SharedString = String::new(),
        items: ModelRc<ItemRow> = Vec::new(),
        subtotal: SharedString = String::new(),
        has_discount: bool = false,
        discount: SharedString = String::new(),
        has_tax: bool = false,
        tax_label: SharedString = String::new(),
        tax: SharedString = String::new(),
        total: SharedString = String::new(),
        notes: SharedString = String::new(),
        payment: SharedString = String::new(),
        terms: SharedString = String::new(),
        footer_note: SharedString = String::new(),
        file_name: SharedString = String::new(),
    }
}

global! {

    pub struct BackupState {
        has_password: bool = false,
        password_info: SharedString = String::new(),
        password_editing: bool = false,
        new_password: SharedString = String::new(),
        confirm_password: SharedString = String::new(),
        password_error: SharedString = String::new(),
        password_saving: bool = false,

        frequency: SharedString = s("off"),
        to_folder: bool = false,
        folder: SharedString = String::new(),
        to_drive: bool = false,
        keep: i32 = 10,
        folder_status: SharedString = String::new(),
        drive_status: SharedString = String::new(),
        folder_failed: bool = false,
        drive_failed: bool = false,
        drive_available: bool = false,
        drive_unavailable_reason: SharedString = String::new(),
        drive_connected: bool = false,
        drive_account: SharedString = String::new(),
        connecting: bool = false,
        busy: bool = false,
        busy_text: SharedString = String::new(),
        drive_list_visible: bool = false,
        drive_list_loading: bool = false,
        drive_backups: ModelRc<DriveBackupRow> = Vec::new(),
        unlock_visible: bool = false,
        unlock_info: SharedString = String::new(),
        unlock_password: SharedString = String::new(),
        unlock_error: SharedString = String::new(),
        unlock_working: bool = false,
    }
}

callbacks! {
    pub struct FormsCallbacks for Forms {
        fn error_for(key: SharedString, version: i32) -> SharedString;
        fn edited(key: SharedString);
    }
}

callbacks! {
    pub struct Api for Api {
        fn navigate(page: SharedString);
        fn lock();
        fn dismiss_toast();
        fn confirm_accepted();
        fn confirm_cancelled();
        fn copy_text(text: SharedString);
        fn file_picked(index: i32);
        fn file_picker_cancel();
        fn file_picker_up();
        fn file_picker_place(index: i32);
        fn file_picker_here();
        fn back() -> bool;

        fn pin_key(key: SharedString);
        fn auth_continue();
        fn auth_forgot();
        fn auth_back();
        fn biometric_unlock();
        fn biometric_enable();
        fn biometric_skip();
        fn set_biometric(on: bool);
        fn biometric_result(purpose: SharedString, code: i32, message: SharedString);

        fn refresh_dashboard();

        fn orders_search();
        fn new_order();
        fn open_order(id: i32);
        fn edit_order(id: i32);
        fn delete_order(id: i32);
        fn set_order_status(id: i32, status: SharedString);
        fn order_item_edited(index: i32, field: SharedString, value: SharedString);
        fn order_add_item();
        fn order_remove_item(index: i32);
        fn order_recalc();
        fn order_customer_chosen(index: i32);
        fn order_customer_search();
        fn order_item_chosen(row: i32, choice: i32);
        fn order_batch_chosen(row: i32, batch: i32);
        fn order_template_chosen(index: i32);
        fn order_save();
        fn order_cancel();
        fn generate_invoice();

        fn invoices_search();
        fn download_version(id: i32);
        fn open_version(id: i32);
        fn open_latest(id: i32);
        fn download_latest(id: i32);

        fn customers_search();
        fn new_customer(from_order: bool);
        fn edit_customer(id: i32);
        fn delete_customer(id: i32);
        fn customer_save();
        fn customer_cancel();
        fn customer_orders(id: i32);

        fn items_search();
        fn new_item();
        fn edit_item(id: i32);
        fn delete_item(id: i32);
        fn item_save();
        fn item_back();
        fn item_pick_image();
        fn item_remove_image();
        fn new_batch();
        fn edit_batch(id: i32);
        fn delete_batch(id: i32);
        fn batch_save();
        fn batch_cancel();

        fn new_template();
        fn edit_template(id: i32);
        fn duplicate_template(id: i32);
        fn delete_template(id: i32);
        fn default_template(id: i32);
        fn import_template();
        fn export_template(id: i32);
        fn template_tab(tab: SharedString);
        fn template_accent_edited();
        fn template_pick_logo();
        fn template_remove_logo();
        fn template_save();
        fn template_cancel();
        fn template_export_current();

        fn run_report();
        fn report_preset(preset: SharedString);
        fn export_report();

        fn create_backup();
        fn restore_backup();
        fn change_pin();
        fn regenerate_key();
        fn open_data_dir();
        fn set_theme(mode: SharedString);

        fn backup_password_edit(open: bool);
        fn backup_password_save();
        fn schedule_frequency(frequency: SharedString);
        fn schedule_to_folder(on: bool);
        fn schedule_choose_folder();
        fn schedule_to_drive(on: bool);
        fn schedule_keep(keep: i32);
        fn schedule_run_now();
        fn drive_connect();
        fn drive_cancel_connect();
        fn drive_disconnect();
        fn drive_backup_now();
        fn drive_restore();
        fn drive_restore_pick(index: i32);
        fn drive_list_close();
        fn backup_unlock();
        fn backup_unlock_cancel();
    }
}
