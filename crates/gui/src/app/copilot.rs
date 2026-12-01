//! First-party Copilot state and actions; no plugin and no WhatsApp send path.
use gpui::{AppContext as _, Context, Entity, WeakEntity, Window};
use gpui_component::input::InputState;
use oxidezap_core::{copilot_commands::Command, copilot_gemini as ai};
use serde_json::Value;

use super::WhatsAppApp;

pub(super) struct CopilotState {
    key: Option<String>,
    model: String,
    key_input: Option<Entity<InputState>>,
    model_input: Option<Entity<InputState>>,
    status: String,
    serial: u64,
    busy: bool,
    // These are private view state, not ChatMessage or persistent history.
    result: Option<(String, String)>,
    result_is_draft: bool,
}
impl Default for CopilotState {
    fn default() -> Self {
        Self { key: None, model: ai::DEFAULT_MODEL.into(), key_input: None, model_input: None,
            status: "Not connected".into(), serial: 0, busy: false, result: None, result_is_draft: false }
    }
}
impl CopilotState {
    pub(super) fn reset(&mut self) {
        let serial = self.serial.wrapping_add(1);
        *self = Self::default();
        self.serial = serial;
    }
}
impl WhatsAppApp {
    pub fn ensure_copilot_fields(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.copilot.key_input.is_none() && self.copilot.key.is_none() {
            self.copilot.key_input = Some(cx.new(|cx| InputState::new(window,cx)
                .masked(true).placeholder("Personal Gemini API key")));
        }
        if self.copilot.model_input.is_none() {
            let model = crate::platform::copilot_profile::load().model.unwrap_or_else(||self.copilot.model.clone());
            self.copilot.model_input = Some(cx.new(|cx| InputState::new(window,cx).default_value(model)));
        }
    }
    pub fn copilot_fields(&self) -> Option<(&Entity<InputState>, &Entity<InputState>)> {
        Some((self.copilot.key_input.as_ref()?,self.copilot.model_input.as_ref()?))
    }
    pub fn copilot_status(&self) -> &str { &self.copilot.status }
    pub fn copilot_busy(&self) -> bool { self.copilot.busy }
    pub fn copilot_connected(&self) -> bool { self.copilot.key.is_some() }
    pub fn copilot_result(&self, jid: &str) -> Option<&str> {
        self.copilot.result.as_ref().filter(|(chat,_)| chat == jid).map(|(_,text)|text.as_str())
    }
    pub fn copilot_result_is_draft(&self, jid: &str) -> bool {
        self.copilot.result_is_draft && self.copilot_result(jid).is_some()
    }
    pub fn run_copilot_for_chat(&mut self, jid: &str, command: Command, arguments: &str, cx: &mut Context<Self>) {
        if self.selected_chat_jid().as_deref() == Some(jid) {
            self.run_copilot_command(command, arguments, cx);
        }
    }
    pub fn insert_copilot_draft(&mut self, jid: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.selected_chat_jid().as_deref() != Some(jid) || !self.can_send()
            || self.copilot.busy || !self.copilot_result_is_draft(jid) || self.edit_draft.is_some() { return; }
        let Some(text) = self.copilot_result(jid).map(str::to_owned) else { return; };
        let Some(input) = self.input_area() else { return; };
        let inserted = input.update(cx, |input,cx| input.insert_private_draft(&text,window,cx));
        if inserted { self.clear_copilot_result(jid,cx); }
        else { self.notify_user("The composer already contains a draft or is busy. Copy the AI text instead.",super::notices::Tone::Problem,cx); }
    }
    pub(super) fn set_private_service_result(&mut self,jid:String,text:String,draft:bool,cx:&mut Context<Self>){self.copilot.result=Some((jid,text));self.copilot.result_is_draft=draft;cx.notify();}
    pub fn clear_copilot_result(&mut self, jid: &str, cx: &mut Context<Self>) {
        if self.copilot.result.as_ref().is_some_and(|(chat,_)|chat==jid) {
            self.copilot.result=None;
            self.copilot.result_is_draft=false;
            cx.notify();
        }
    }
    pub fn disconnect_copilot(&mut self, cx: &mut Context<Self>) {
        self.copilot.reset();
        cx.notify();
    }
    pub fn configure_copilot(&mut self, cx: &mut Context<Self>) {
        if self.copilot.busy { return; }
        let Some((key,model)) = self.copilot_fields() else { return; };
        let key = key.read(cx).value().trim().to_owned();
        let model = model.read(cx).value().trim().to_owned();
        if !ai::valid_key(&key) || !ai::valid_model(&model) {
            self.copilot.status = "Enter a valid personal key and Gemini model.".into();
            cx.notify();
            return;
        }
        // Drop the input entity, including its undo buffer. Never persist
        // provider keys in browser storage, the chat database or a log.
        self.copilot.key_input = None;
        self.copilot.key = Some(key.clone());
        self.copilot.model = model.clone();
        self.copilot.status = "Testing Gemini with synthetic text…".into();
        self.run_copilot(None,false,key,model,ai::probe(),cx);
    }
    pub fn open_copilot_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_settings(window,cx);
        self.set_settings_section(super::SettingsSection::Copilot,cx);
    }
    pub fn run_copilot_command(&mut self, command: Command, arguments: &str, cx: &mut Context<Self>) {
        let Some(jid) = self.selected_chat_jid() else { return; };
        if self.copilot.busy || self.service_busy() { self.notify_user("Copilot is already processing a request.",super::notices::Tone::Info,cx); return; }
        self.copilot.result_is_draft=false;
        if command == Command::Help {
            self.copilot.result = Some((jid,"Private commands: /ask question, /summary, /reply instruction, /rewrite instruction, /translate language, /recall query, /stickers query (private previews). // sends a literal slash. Nothing here is sent to WhatsApp.".into()));
            cx.notify();
            return;
        }
        use oxidezap_core::copilot_services::Operation;
        let remote=match command{
            Command::Recall=>Some(Operation::Recall{chat:jid.clone(),query:arguments.into()}),
            Command::Stickers=>Some(Operation::Stickers{query:arguments.into()}),
            Command::Reply|Command::Rewrite if self.service_verified()=>Some(Operation::Draft{chat:jid.clone(),instruction:arguments.into()}),
            _=>None,
        };
        if let Some(op)=remote{
            if !self.service_verified(){self.set_private_service_result(jid,"Connect the private backend in Settings → Copilot.".into(),false,cx);return}
            self.set_private_service_result(jid.clone(),"Copilot is retrieving private results…".into(),false,cx);
            self.remote_private_operation(jid,op,cx);
            return
        }
        let Some(key) = self.copilot.key.clone() else {
            self.copilot.result = Some((jid,"Connect your personal Gemini account in Settings → Copilot first.".into()));
            cx.notify();
            return;
        };
        let Some(chat) = self.selected_chat_data() else { return; };
        let messages = chat.messages.iter()
            .filter(|m| m.is_text && !m.revoked && m.media.is_none() && m.system.is_none()
                && m.poll.is_none() && m.business.is_none() && !m.is_failed()
                && !m.delivery().is_some_and(|status| !status.has_left_this_device()))
            .map(|m| (m.is_from_me,m.content.as_str()));
        let payload = match ai::payload(command,arguments,messages) {
            Ok(p) => p,
            Err(e) => {
                self.copilot.result=Some((jid,e.into()));
                cx.notify();
                return;
            }
        };
        self.copilot.result = Some((jid.clone(),"Gemini is processing the loaded text…".into()));
        self.run_copilot(Some(jid),matches!(command,Command::Reply|Command::Rewrite),key,self.copilot.model.clone(),payload,cx);
    }
    fn run_copilot(&mut self, chat: Option<String>, draft: bool, key: String, model: String, payload: Value, cx: &mut Context<Self>) {
        self.copilot.serial = self.copilot.serial.wrapping_add(1);
        let serial = self.copilot.serial;
        self.copilot.busy = true;
        cx.notify();
        cx.spawn(async move |entity: WeakEntity<Self>, cx| {
            #[cfg(not(target_family="wasm"))]
            let result = cx.background_spawn(async move {
                oxidezap_core::copilot_http::gemini_generate(&key,&model,&payload)
            }).await;
            #[cfg(target_family="wasm")]
            let result = web_generate(&key,&model,&payload).await;
            let _ = entity.update(cx, |app,cx| {
                // A disconnect or account departure disowns every in-flight result.
                if app.copilot.serial != serial { return; }
                app.copilot.busy = false;
                match chat {
                    None => {
                        app.copilot.status = match result {
                            Ok(_) => {crate::platform::copilot_profile::remember_model(&app.copilot.model); "Gemini connected · synthetic request succeeded".into()},
                            Err(e) => { app.copilot.key=None; format!("Connection failed: {e}") }
                        };
                    }
                    Some(jid) => {
                        app.copilot.result_is_draft = draft && result.is_ok();
                        app.copilot.result=Some((jid,match result {
                            Ok(text)=>text,
                            Err(e)=>format!("Copilot: {e}")
                        }));
                    }
                }
                cx.notify();
            });
        }).detach();
    }
}

#[cfg(target_family="wasm")]
async fn web_generate(key:&str,model:&str,payload:&Value)->Result<String,&'static str>{
    use wasm_bindgen::{JsCast as _,JsValue};
    use wasm_bindgen_futures::JsFuture;
    use web_sys::{Request,RequestInit,RequestMode,RequestRedirect,RequestCredentials,RequestCache,Response};
    if !ai::valid_key(key) { return Err("Invalid Gemini key."); }
    let endpoint=ai::endpoint(model).ok_or("Invalid Gemini model.")?;
    let fetch=async {
        let window=web_sys::window().ok_or("Browser window unavailable.")?;
        let init=RequestInit::new();
        init.set_method("POST");
        init.set_mode(RequestMode::Cors);
        init.set_redirect(RequestRedirect::Error);
        init.set_credentials(RequestCredentials::Omit);
        init.set_cache(RequestCache::NoStore);
        init.set_body(&JsValue::from_str(&payload.to_string()));
        let request=Request::new_with_str_and_init(&endpoint,&init).map_err(|_|"Request unavailable.")?;
        request.headers().set("Content-Type","application/json").map_err(|_|"Invalid header.")?;
        request.headers().set("x-goog-api-key",key).map_err(|_|"Invalid key.")?;
        let response:Response=JsFuture::from(window.fetch_with_request(&request)).await
            .map_err(|_|"Gemini network request failed (check browser access).")?
            .dyn_into().map_err(|_|"Invalid response.")?;
        if !response.ok() { return Err("Gemini rejected the request. Check key, model and quota."); }
        let body=JsFuture::from(response.text().map_err(|_|"Response unavailable.")?).await
            .map_err(|_|"Response unavailable.")?.as_string().ok_or("Invalid response.")?;
        if body.len()>512*1024 { return Err("Response too large."); }
        let value=serde_json::from_str(&body).map_err(|_|"Invalid Gemini response.")?;
        ai::decode(&value)
    };
    crate::platform::with_timeout(fetch,std::time::Duration::from_secs(30)).await
        .unwrap_or(Err("Gemini request timed out."))
}
