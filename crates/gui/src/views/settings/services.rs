//! Scoped cloud services; separate from personal Gemini text mode.
use gpui::{AnyElement,App,Entity,IntoElement,ParentElement,Styled,div,InteractiveElement as _,StatefulInteractiveElement as _};
use gpui_component::{ActiveTheme as _,Disableable as _};
use gpui_component::button::{Button,ButtonVariants as _};
use gpui_component::input::Input;
use gpui_component::link::Link;
use oxidezap_core::copilot_services::Operation;
use crate::{app::WhatsAppApp,theme::Metrics};
pub fn render(app:&WhatsAppApp,entity:Entity<WhatsAppApp>,metrics:Metrics,cx:&App)->AnyElement{
    let connect=entity.clone();let disconnect=entity.clone();
    let mut body=div().flex().flex_col().gap(metrics.space_lg())
        .child(div().text_size(metrics.text_heading()).font_weight(gpui::FontWeight::SEMIBOLD).child("Copilot services"))
        .child(div().text_size(metrics.text_small()).text_color(cx.theme().muted_foreground)
            .child("Connect an authorized private service to enable AI calls, conversation policies, calendars and activity. The service must match your linked WhatsApp account. Do not enter an MCP or operator token. The verified origin is remembered on this device. The dedicated token remains in memory only."))
        .child(super::panes::card(vec![("Connection".into(),app.service_status().into()),("Write actions".into(),if app.service_writes(){"Enabled"}else{"Unavailable"}.into())],metrics,cx));
    if let Some((url,token))=app.service_fields(){
        body=body.child(div().child("Backend origin")).child(Input::new(url).w_full().disabled(app.service_busy()))
            .child(div().child("Dedicated client token")).child(Input::new(token).w_full().disabled(app.service_busy()))
            .child(Button::new("service-connect").label("Verify identity and connect").disabled(app.service_busy()).on_click(move|_,_,cx|{connect.update(cx,|app,cx|app.connect_services(cx));}));
    }
    if app.service_has_connection(){
        body=body.child(Button::new("service-disconnect").label("Disconnect services").outline().disabled(app.service_busy()).on_click(move|_,_,cx|{disconnect.update(cx,|app,cx|app.disconnect_services(cx));}));
    }
    if app.service_verified(){
        for (id,label,op) in [("runtime","Backend runtime",Operation::Runtime),("provider","Gemini and embedding usage",Operation::ProviderStatus),("voice","AI voice readiness",Operation::Voice),("outbound","Outbound safety",Operation::Outbound),("apple","iCloud status",Operation::AppleCalendar),("google","Google Calendar status",Operation::GoogleCalendar),("audit","AI activity",Operation::Activity)]{
            let target=entity.clone();
            body=body.child(Button::new(id).label(label).outline().disabled(app.service_busy())
                .on_click(move|_,_,cx|{target.update(cx,|app,cx|app.remote_operation(op.clone(),false,cx));}));
        }
        let google=entity.clone();let apple=entity.clone();
        body=body.child(div().flex().gap(metrics.space_md())
            .child(Button::new("google-consent").label("Authorize Google Calendar").disabled(app.service_busy()||!app.service_writes())
                .on_click(move|_,_,cx|{google.update(cx,|app,cx|app.remote_operation(Operation::GoogleConnect,true,cx));}))
            .child(Button::new("apple-probe").label("Test iCloud").disabled(app.service_busy()||!app.service_writes())
                .on_click(move|_,_,cx|{apple.update(cx,|app,cx|app.remote_operation(Operation::AppleProbe,true,cx));})));
        if let Some(url)=app.service_consent(){body=body.child(Link::new("consent-link").href(url.to_owned()).child("Continue to Google consent"));}
    }
    if !app.service_details().is_empty(){body=body.child(div().id("service-details").max_h(gpui::px(260.)).overflow_y_scroll().p(metrics.space_md()).rounded(metrics.radius_md()).bg(cx.theme().secondary).text_size(metrics.text_secondary()).child(app.service_details().to_owned()));}
    body.into_any_element()
}
