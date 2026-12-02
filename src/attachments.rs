//! Project-scoped attachment transfer within the public SDK's byte limits.
use super::*;
use pitwall_extension::files::{self, Root};
use serde_json::json;
impl Inbox {
    pub(super) fn render_files(
        &mut self,
        view: &str,
        key: &ThreadKey,
        cx: &mut Cx<Self>,
    ) -> AnyElement {
        let mut p=v_flex().gap_2().child(text("Attach a project file (up to 8 MiB or your server's smaller limit). Project read access is needed only for Upload. For other folders or larger files, use Open Agention.").text_sm());
        let path_key = format!("{}:upload", key.id());
        let input_key = path_key.clone();
        p = p.child(
            input("upload-path")
                .placeholder("Path relative to this project, e.g. logs/build.log")
                .value(
                    self.advanced
                        .fields
                        .get(&path_key)
                        .cloned()
                        .unwrap_or_default(),
                )
                .on_change(cx.listener(move |t: &mut Inbox, v: &str, cx| {
                    t.advanced.fields.insert(input_key.clone(), v.into());
                    cx.notify();
                })),
        );
        let k = key.clone();
        let v = view.to_string();
        p = p.child(
            button("Upload attachment")
                .id("upload-file")
                .disabled(self.advanced.busy)
                .on_click(
                    cx.listener(move |t: &mut Inbox, _, cx| t.upload_file(&v, k.clone(), cx)),
                ),
        );
        for upload in self.uploads.get(key).cloned().unwrap_or_default() {
            let k = key.clone();
            let id = upload.upload.clone();
            let name = upload.name.clone();
            p = p.child(
                h_flex()
                    .gap_2()
                    .child(text(format!("Ready to attach: {name}")))
                    .child(
                        button("Remove pending attachment")
                            .small()
                            .on_click(cx.listener(move |t: &mut Inbox, _, cx| {
                                t.remove_upload(k.clone(), id.clone(), cx)
                            })),
                    ),
            );
        }
        let web_url=format!("{}/t/{}",self.server,key.number);
        p=p.child(button("Open this thread for web drafts or larger files").id("web-thread-files").small().on_click(cx.listener(move|t:&mut Inbox,_,cx|{t.open_browser(web_url.clone());cx.notify();})));
        if let Some(path) = self.advanced.image_preview.clone() {
            p = p.child(image_data(path).w_full().h(px(260.)));
        }
        if let Some(preview) = self.advanced.preview.clone() {
            p = p.child(
                self.section("attachment-text-preview","Attachment text preview (first 64 KiB)",true,cx)
                    .child(text(preview).text_sm()),
            );
        }
        p.into_any()
    }
    pub(super) fn clear_preview(&mut self) {
        if let Some(path) = self.advanced.image_preview.take() {
            let _ = files::delete(&Root::Data, &path);
        }
        self.advanced.preview = None;
    }
    fn upload_file(&mut self, view: &str, key: ThreadKey, cx: &mut Cx<Self>) {
        if self.uploads.get(&key).is_some_and(|v| v.len() >= 10) {
            self.setup_notice=Some("A message can carry at most 10 attachments. Send or remove a pending attachment first.".into());
            cx.notify();
            return;
        }
        if !cx.is_granted("files.read") {
            self.setup_notice=Some("Allow project file reading in Permissions to upload. Connecting your inbox does not need file access.".into());
            cx.notify();
            return;
        }
        let path = self
            .advanced
            .fields
            .get(&format!("{}:upload", key.id()))
            .cloned()
            .unwrap_or_default();
        if files::project(view).is_none() {
            self.setup_notice=Some("Open Agention in a project slot to upload its files, or use the web UI for another folder.".into());
            cx.notify();
            return;
        }
        let bytes = match files::read(&Root::project(view), &path) {
            Ok(b) if b.len() <= 8 * 1024 * 1024 => b,
            _ => {
                self.setup_notice=Some("Could not read this project file. Check its relative path and read permission; files larger than 8 MiB need the web UI.".into());
                cx.notify();
                return;
            }
        };
        let name = path.rsplit('/').next().unwrap_or("");
        if name.is_empty() {
            return;
        }
        let kind = match name.rsplit('.').next().unwrap_or("") {
            "png" => "image/png",
            "jpg" | "jpeg" => "image/jpeg",
            "pdf" => "application/pdf",
            "txt" | "log" | "md" => "text/plain",
            "json" => "application/json",
            _ => "application/octet-stream",
        };
        let req = net::Request::post(format!(
            "{}/api/s/{}/{}/uploads?name={}",
            self.server,
            encode(&key.agent),
            encode(&key.session),
            encode(name)
        ))
        .bearer("apiKey")
        .header("Agention-API", "10")
        .header("Content-Type", kind)
        .body(bytes);
        self.advanced.busy = true;
        let generation = self.generation;
        let result=cx.fetch(req,move|t,r,cx|{if t.generation!=generation{return;}t.advanced.busy=false;
            match r {Ok(r)if r.ok()=>match r.json::<Upload>(){Ok(u)=>{t.uploads.entry(key.clone()).or_default().push(u);t.setup_notice=Some("Uploaded privately. Add a reply and send to attach it; Undo still applies.".into());},Err(_)=>t.setup_notice=Some("The server returned an invalid upload receipt.".into())},_=>t.setup_notice=Some("Upload failed. Check threads:write, the server file limit and network access. No reply was sent.".into())}cx.notify();});
        if result.is_err() {
            self.advanced.busy = false;
            self.setup_notice = Some("Allow network access to upload, then retry.".into());
            cx.notify();
        }
    }
    fn remove_upload(&mut self, key: ThreadKey, id: String, cx: &mut Cx<Self>) {
        let generation = self.generation;
        let req = net::Request::post(format!(
            "{}/api/s/{}/{}/uploads/{}/remove",
            self.server,
            key.agent,
            key.session,
            encode(&id)
        ))
        .bearer("apiKey")
        .header("Agention-API", "10")
        .json(&json!({}));
        let _=cx.fetch(req,move|t,r,cx|{if t.generation!=generation{return;}
            if r.is_ok_and(|r|r.ok()){if let Some(items)=t.uploads.get_mut(&key){items.retain(|u|u.upload!=id);}}else{t.setup_notice=Some("Could not remove the pending upload. It may have expired or already been attached.".into());}cx.notify();});
    }
    pub(super) fn fetch_attachment(
        &mut self,
        view: String,
        key: ThreadKey,
        seq: u64,
        name: String,
        save: bool,
        cx: &mut Cx<Self>,
    ) {
        if save && !cx.is_granted("files.write") {
            self.setup_notice=Some("Allow project file writing in Permissions to save an attachment. Preview does not need this permission.".into());
            cx.notify();
            return;
        }
        let image = matches!(
            name.rsplit('.')
                .next()
                .unwrap_or("")
                .to_ascii_lowercase()
                .as_str(),
            "png" | "jpg" | "jpeg" | "gif" | "webp"
        );
        let mut req = self.request(&format!(
            "{}/messages/{seq}/files/{}",
            key.path(),
            encode(&name)
        ));
        if !save && !image {
            req = req.header("Range", "bytes=0-65535");
        }
        let generation = self.generation;
        let result=cx.fetch(req,move|t,r,cx|{
            if t.generation!=generation {return;}
            match r {
                Ok(r) if r.ok()=> {
                    if save {
                        if r.body.len()>8*1024*1024 {t.setup_notice=Some("This file exceeds the SDK's 8 MiB save limit. Download it in Agention's web UI.".into());}
                        else {
                            let safe_name=name.replace(['/', '\\'],"_");
                            let path=format!("agention-downloads/{}-{seq}-{safe_name}",key.number);
                            let _=files::make_folder(&Root::project(&view),"agention-downloads");
                            t.setup_notice=Some(match files::create(&Root::project(&view),&path,&r.body) {
                                Ok(())=>format!("Saved {path}. Existing files are never overwritten."),
                                Err(_)=>"Could not save: open the inbox in a project slot and allow project writing. Existing downloads are never overwritten.".into()
                            });
                        }
                    } else if image&&r.header("Content-Type").is_some_and(|v|matches!(v.split(';').next().unwrap_or(""),"image/png"|"image/jpeg"|"image/gif"|"image/webp")) {
                        if r.body.len()>8*1024*1024 {t.setup_notice=Some("This image exceeds the SDK's 8 MiB preview limit. Open it in Agention's web UI.".into());}
                        else {
                            let path=format!("previews/{}-{seq}-{}",key.number,name.replace(['/', '\\'],"_"));
                            t.clear_preview();
                            match files::write(&Root::Data,&path,&r.body) {
                                Ok(())=>{t.advanced.image_preview=Some(path);},
                                Err(_)=>t.setup_notice=Some("Could not store the image preview. Open the thread in Agention.".into())
                            }
                        }
                    } else {
                        t.clear_preview();
                        t.advanced.preview=Some(match std::str::from_utf8(&r.body[..r.body.len().min(65536)]) {
                            Ok(text)=>text.to_string(),
                            Err(_)=>"This attachment cannot be previewed here. Save it to the project or open the thread in Agention.".into()
                        });
                    }
                },
                _=>t.setup_notice=Some("Could not fetch this attachment. Check key scope, file availability and network access; open Agention for files beyond host limits.".into())
            }
            cx.notify();
        });
        if result.is_err() {
            self.setup_notice =
                Some("Allow network access to fetch attachments, then try again.".into());
            cx.notify();
        }
    }
}
