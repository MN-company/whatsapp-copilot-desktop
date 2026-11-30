//! First-party Copilot settings, using the existing product theme and inputs.
use gpui::{AnyElement, App, Entity, IntoElement, ParentElement, Styled, div};
use gpui_component::{ActiveTheme as _, Disableable as _};
use gpui_component::button::{Button, ButtonVariants as _};
use gpui_component::input::Input;
use crate::{app::WhatsAppApp, theme::Metrics};

pub fn render(app:&WhatsAppApp, entity:Entity<WhatsAppApp>, metrics:Metrics, cx:&App)->AnyElement {
    let save=entity.clone();
    let disconnect=entity.clone();
    let mut body=div().flex().flex_col().gap(metrics.space_lg())
        .max_w(metrics.reading_width())
        .child(div().text_size(metrics.text_heading()).font_weight(gpui::FontWeight::SEMIBOLD).child("Gemini"))
        .child(div().text_size(metrics.text_small()).text_color(cx.theme().muted_foreground)
            .child("Private assistant for the selected conversation. Explicit commands send up to 30 loaded text messages to Google Gemini, never to the contact. No background replies are enabled by this connection."))
        .child(super::panes::card(vec![
            ("Provider".into(),"Google Gemini".into()),
            ("Status".into(),app.copilot_status().to_owned()),
            ("Credential lifetime".into(),"This session only".into()),
        ],metrics,cx));
    if let Some((key,model))=app.copilot_fields(){
        body=body
            .child(div().text_size(metrics.text_small()).child("Personal API key"))
            .child(Input::new(key).w_full().disabled(app.copilot_busy()))
            .child(div().text_size(metrics.text_small()).child("Model"))
            .child(Input::new(model).w_full().disabled(app.copilot_busy()))
            .child(div().text_size(metrics.text_meta()).text_color(cx.theme().muted_foreground)
                .child("Use your own restricted key. The key stays in this running client and is sent only to Google; it is not saved. Browser mode is an experimental personal-key setup, not a hosted shared-key service."))
            .child(div().flex().gap(metrics.space_md())
                .child(Button::new("copilot-connect").label("Connect and test").disabled(app.copilot_busy())
                    .on_click(move |_,_,cx| {save.update(cx,|app,cx|app.configure_copilot(cx));}))
                );
    }
    if app.copilot_connected() {
        body=body.child(Button::new("copilot-disconnect").label("Disconnect").outline()
            .on_click(move |_,_,cx| {disconnect.update(cx,|app,cx|app.disconnect_copilot(cx));}));
    }
    body.child(super::services::render(app,entity,metrics,cx)).into_any_element()
}
