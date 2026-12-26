//! Text entry entities the scenes share, created once a window exists

use gpui::{AppContext, Context, Entity, Window};
use material_gpui::features::autocomplete::{Autocomplete, AutocompleteVariant};
use material_gpui::features::list::ListItem;
use material_gpui::features::search::{SearchBar, SearchViewMode};
use material_gpui::features::text_field::{TextField, TextFieldVariant};

use crate::app::Gallery;

#[derive(Clone)]
pub struct Inputs {
    pub mail_search: Entity<SearchBar>,
    pub to: Entity<TextField>,
    pub subject: Entity<TextField>,
    pub body: Entity<TextField>,
    pub destination: Entity<TextField>,
    pub guests: Entity<TextField>,
    pub budget: Entity<TextField>,
    pub promo: Entity<TextField>,
    pub notes: Entity<TextField>,
    pub loyalty: Entity<TextField>,
    /// Date field of the flight date dialog's input mode
    pub flight_date: Entity<TextField>,
    /// Settings timezone autocomplete and password field with visibility toggle & right-click menu
    pub settings_timezone: Entity<Autocomplete>,
    pub settings_password: Entity<TextField>,
    /// Components sandbox inputs
    pub comp_autocomplete_filled: Entity<Autocomplete>,
    pub comp_autocomplete_outlined: Entity<Autocomplete>,
    pub comp_textfield: Entity<TextField>,
}

/// People the mail search suggests
const CONTACTS: [&str; 6] = ["Ali Connors", "Sandra Adams", "Trevor Hansen", "Britta Holt", "Jennifer Kim", "Kai Ito"];

impl Inputs {
    pub fn new(window: &mut Window, cx: &mut Context<Gallery>) -> Self {
        use TextFieldVariant::{Filled, Outlined};
        let suggest = |q: &str, _: &mut Window, _: &mut gpui::App| {
            let q = q.to_lowercase();
            CONTACTS
                .iter()
                .enumerate()
                .filter(|(_, c)| c.to_lowercase().contains(&q))
                .map(|(i, c)| {
                    gpui::IntoElement::into_any_element(
                        ListItem::new(("contact", i), *c).leading_icon("history").transparent().on_click(|_, _, _| {}),
                    )
                })
                .collect()
        };
        let mail_search = cx.new(|cx| {
            SearchBar::new("mail-search", window, cx)
                .placeholder("Search in mail", cx)
                .mode(SearchViewMode::Docked)
                .avatar("A")
                .suggestions(suggest)
        });
        let mut field =
            |id: &'static str, variant, cx: &mut Context<Gallery>, f: &dyn Fn(TextField, &mut Context<TextField>) -> TextField| {
                cx.new(|cx| {
                    let t = TextField::new(id, variant, window, cx);
                    f(t, cx)
                })
            };
        let to = field("compose-to", Filled, cx, &|t, _| t.label("To").leading_icon("person"));
        let subject = field("compose-subject", Filled, cx, &|t, _| t.label("Subject"));
        let body = field("compose-body", Filled, cx, &|t, cx| t.label("Message").multiline(true, cx));
        let destination = field("trip-destination", Outlined, cx, &|t, cx| {
            t.label("Destination")
                .leading_icon("location_on")
                .trailing_icon("cancel")
                .trailing_accessible_label("Clear destination")
                .initial_text("Kyoto, Japan", cx)
        });
        let guests = field("trip-guests", Outlined, cx, &|t, cx| t.label("Guests").suffix("adults").initial_text("3", cx));
        let budget = field("trip-budget", Outlined, cx, &|t, _| t.label("Nightly budget").prefix("$").suffix("USD").placeholder("0"));
        let promo = field("trip-promo", Filled, cx, &|t, cx| {
            t.label("Promo code").trailing_icon("error").error(true).supporting("This code has expired").initial_text("AUTUMN24", cx)
        });
        let notes = field("trip-notes", Filled, cx, &|t, cx| {
            t.label("Notes for the host").max_chars(120, cx).initial_text("Arriving on the late train", cx)
        });
        let loyalty =
            field("trip-loyalty", Filled, cx, &|t, cx| t.label("Loyalty number").supporting("Sign in to add one").disabled(true, cx));
        let flight_date = field("flight-date", Outlined, cx, &|t, _| t.label("Date").placeholder("MM/DD/YYYY").supporting("MM/DD/YYYY"));
        let settings_password = field("settings-pass", Outlined, cx, &|t, cx| {
            t.label("Device passphrase").leading_icon("lock").password(true, cx).password_toggle(true).initial_text("material-gpui", cx)
        });
        let comp_textfield = field("comp-tf", Outlined, cx, &|t, cx| {
            t.label("Right-click for context menu").clearable(true).initial_text("Select or right-click me", cx)
        });
        let clear = destination.clone();
        destination.update(cx, |f, _| f.set_on_trailing(move |_, _, cx| clear.update(cx, |f, cx| f.set_text("", cx))));
        let settings_timezone = cx.new(|cx| {
            Autocomplete::with_field("settings-tz", AutocompleteVariant::Filled, window, cx, |t, cx| {
                t.label("Time zone").leading_icon("public").initial_text("Asia/Tokyo (UTC+9)", cx)
            })
            .options([
                "Asia/Tokyo (UTC+9)",
                "Asia/Shanghai (UTC+8)",
                "Europe/Zurich (UTC+1)",
                "Europe/London (UTC+0)",
                "America/Los_Angeles (UTC-8)",
                "America/New_York (UTC-5)",
            ])
        });
        let comp_autocomplete_filled = cx.new(|cx| {
            Autocomplete::with_field("comp-ac-filled", AutocompleteVariant::Filled, window, cx, |t, cx| {
                t.label("City").leading_icon("location_city").initial_text("Kyoto", cx)
            })
            .options(["Kyoto", "Annecy", "San Francisco", "Reykjavik", "Zurich", "Tokyo"])
        });
        let comp_autocomplete_outlined = cx.new(|cx| {
            Autocomplete::with_field("comp-ac-outlined", AutocompleteVariant::Outlined, window, cx, |t, _| {
                t.label("Theme preset").placeholder("Filter presets...")
            })
            .options(["Tonal Spot", "Vibrant", "Expressive", "Fidelity", "Content", "Neutral"])
        });
        Self {
            mail_search,
            to,
            subject,
            body,
            destination,
            guests,
            budget,
            promo,
            notes,
            loyalty,
            flight_date,
            settings_timezone,
            settings_password,
            comp_autocomplete_filled,
            comp_autocomplete_outlined,
            comp_textfield,
        }
    }
}
