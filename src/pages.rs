use super::*;
use egui::{Align, ComboBox, Layout, Margin, ScrollArea, Shape, Slider, StrokeKind, TextEdit};
fn state(l: &Live, c: &Config) -> (&'static str, Color32) {
    if l.tx.is_some() {
        if l.busy.is_empty() {
            ("Running", TEAL)
        } else {
            ("Working", AMBER)
        }
    } else if !l.idle() {
        (if c.ready { "Working" } else { "Installing" }, AMBER)
    } else if !l.problem.is_empty() || !c.ready {
        ("Needs attention", RED)
    } else {
        ("Stopped", GREY)
    }
}
fn feedback(ui: &mut Ui, l: &Live) {
    if !l.busy.is_empty() {
        ui.colored_label(AMBER, &l.busy);
        if l.progress > 0. {
            bar(ui, l.progress, TEAL)
        }
    }
    if !l.problem.is_empty() {
        ui.colored_label(RED, &l.problem);
    } else if !l.note.is_empty() {
        ui.colored_label(TEAL, &l.note);
    }
}
fn head(ui: &mut Ui, t: &str, back: &str) -> bool {
    let mut clicked = false;
    ui.horizontal(|ui| {
        clicked = button(ui, back, false);
        ui.add_space(4.);
        ui.label(title(t, 25.));
    });
    ui.add_space(6.);
    clicked
}
fn java_picker(ui: &mut Ui, c: &mut Config) {
    ComboBox::from_id_salt("j")
        .width(ui.available_width() - 8.)
        .selected_text(format!("Temurin Java {}", c.java))
        .show_ui(ui, |ui| {
            for j in JAVA_VERSIONS {
                ui.selectable_value(
                    &mut c.java,
                    j,
                    format!(
                        "Java {j}{}",
                        if matches!(j, 8 | 17 | 21 | 25) {
                            "  •  LTS"
                        } else {
                            ""
                        }
                    ),
                );
            }
        });
}
fn resources(ui: &mut Ui, c: &mut Config, (g, n): (u32, usize)) {
    for i in 0..2 {
        let (heading, value, info) = if i == 0 {
            (
                "Memory",
                format!("{} GB", c.ram),
                format!("{g} GB installed"),
            )
        } else {
            (
                "CPU allocation",
                format!("{} threads", c.cores),
                format!("{n} logical processors"),
            )
        };
        ui.horizontal(|ui| {
            ui.label(title(heading, 16.));
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                ui.label(title(&value, 16.).color(TEAL));
            });
        });
        ui.scope(|ui| {
            ui.spacing_mut().slider_width = ui.available_width() - 3.;
            ui.spacing_mut().slider_rail_height = 6.;
            ui.spacing_mut().interact_size.y = 22.;
            ui.visuals_mut().widgets.inactive.bg_fill = Color32::from_rgb(54, 68, 74);
            ui.visuals_mut().widgets.inactive.fg_stroke = Stroke::new(2., TEAL);
            ui.visuals_mut().selection.bg_fill = TEAL;
            ui.visuals_mut().slider_trailing_fill = true;
            if i == 0 {
                ui.add(Slider::new(&mut c.ram, 1..=g).show_value(false));
            } else {
                ui.add(Slider::new(&mut c.cores, 1..=n).show_value(false));
            }
        });
        ui.label(sub(info));
        ui.add_space(5.);
    }
    if c.ram >= g {
        ui.colored_label(
            AMBER,
            "Leave memory for Windows and any other running servers.",
        );
    }
}
fn section(ui: &mut Ui, t: &str) {
    ui.label(title(t, 14.));
}
fn bytes(n: u64) -> String {
    if n >= 1073741824 {
        format!("{:.2} GB", n as f64 / 1073741824.)
    } else {
        format!("{:.1} MB", n as f64 / 1048576.)
    }
}
fn clip(s: &str, n: usize) -> String {
    if s.chars().count() > n {
        format!("{}…", s.chars().take(n).collect::<String>())
    } else {
        s.into()
    }
}
impl App {
    pub(super) fn home(&mut self, ui: &mut Ui) {
        let running = self
            .servers
            .iter()
            .filter(|s| s.live.lock().unwrap().started.is_some())
            .count();
        let (r, _) = ui.allocate_exact_size(vec2(ui.available_width(), 172.), Sense::hover());
        ui.put(
            r,
            egui::Image::new((self.sky.id(), r.size())).corner_radius(17),
        );
        let p = ui.painter();
        p.rect_stroke(
            r,
            17,
            Stroke::new(1., Color32::from_rgb(33, 62, 62)),
            StrokeKind::Inside,
        );
        let at = |x, y| r.left_top() + vec2(x, y);
        p.text(
            at(30., 33.),
            Align2::LEFT_TOP,
            "Your servers",
            bold(34.),
            FG,
        );
        p.text(
            at(31., 87.),
            Align2::LEFT_TOP,
            format!("{} total     /     {running} running", self.servers.len()),
            FontId::proportional(15.),
            TEAL,
        );
        p.text(
            at(31., 119.),
            Align2::LEFT_TOP,
            format!(
                "{} GB RAM    •    {} CPU threads",
                self.hardware.0, self.hardware.1
            ),
            FontId::proportional(13.),
            GREY,
        );
        ui.add_space(14.);
        if self.servers.len() > 4 {
            ui.add(
                TextEdit::singleline(&mut self.query)
                    .hint_text("Search servers")
                    .desired_width(260.)
                    .margin(Margin::symmetric(10, 8)),
            );
            ui.add_space(4.)
        }
        let mut ids = vec![None];
        ids.extend(
            self.servers
                .iter()
                .enumerate()
                .filter(|(_, s)| s.c.name.to_lowercase().contains(&self.query.to_lowercase()))
                .map(|(i, _)| Some(i)),
        );
        let cols = if ui.available_width() < 870. { 2 } else { 3 };
        let w = (ui.available_width() - (cols - 1) as f32 * 16.) / cols as f32;
        for row in ids.chunks(cols) {
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = 16.;
                for &idx in row {
                    let (r, res) = ui.allocate_exact_size(vec2(w, 178.), Sense::click());
                    let res = res.on_hover_cursor(CursorIcon::PointingHand);
                    let hot = res.hovered();
                    let p = ui.painter();
                    let at = |x, y| r.left_top() + vec2(x, y);
                    p.rect_filled(
                        r,
                        15,
                        if hot {
                            Color32::from_rgb(17, 34, 34)
                        } else if idx.is_none() {
                            Color32::from_rgb(9, 20, 21)
                        } else {
                            PANEL
                        },
                    );
                    p.rect_stroke(
                        r,
                        15,
                        Stroke::new(
                            1.,
                            if hot {
                                TEAL
                            } else if idx.is_none() {
                                Color32::from_rgb(38, 86, 79)
                            } else {
                                LINE
                            },
                        ),
                        StrokeKind::Inside,
                    );
                    if let Some(i) = idx {
                        let s = &self.servers[i];
                        let l = s.live.lock().unwrap();
                        let (status, col) = state(&l, &s.c);
                        p.rect_filled(Rect::from_min_size(at(18., 17.), vec2(44., 44.)), 11, DEEP);
                        cube(p, at(40., 38.), TEAL);
                        p.text(
                            at(w - 19., 35.),
                            Align2::RIGHT_CENTER,
                            status,
                            FontId::proportional(13.),
                            col,
                        );
                        p.text(
                            at(20., 73.),
                            Align2::LEFT_TOP,
                            clip(&s.c.name, ((w - 42.) / 13.) as usize),
                            bold(19.),
                            FG,
                        );
                        p.text(
                            at(20., 103.),
                            Align2::LEFT_TOP,
                            format!("{}   /   {}", s.c.kind, clip(&s.c.version, 17)),
                            FontId::proportional(13.),
                            GREY,
                        );
                        let meta = if !l.busy.is_empty() {
                            clip(&l.busy, 34)
                        } else if s.c.props() {
                            format!("{} GB   •   {} CPU   •   :{}", s.c.ram, s.c.cores, s.c.port)
                        } else {
                            format!("{} GB   •   {} CPU", s.c.ram, s.c.cores)
                        };
                        p.text(
                            at(20., 142.),
                            Align2::LEFT_TOP,
                            meta,
                            FontId::proportional(13.),
                            if l.busy.is_empty() { GREY } else { TEAL },
                        );
                        if l.progress > 0. {
                            p.rect_filled(
                                Rect::from_min_size(
                                    at(17., 166.),
                                    vec2((w - 34.) * l.progress, 3.),
                                ),
                                2,
                                TEAL,
                            );
                        }
                        drop(l);
                        if res.clicked() {
                            self.select(i)
                        }
                    } else {
                        p.text(
                            at(w / 2., 49.),
                            Align2::CENTER_CENTER,
                            "Create Server",
                            bold(17.),
                            FG,
                        );
                        let center = at(w / 2., 108.);
                        p.rect_filled(
                            Rect::from_center_size(center, vec2(54., 54.)),
                            15,
                            if hot { TEAL } else { DEEP },
                        );
                        for d in [vec2(11., 0.), vec2(0., 11.)] {
                            p.line_segment(
                                [center - d, center + d],
                                Stroke::new(2.6, if hot { BG } else { TEAL }),
                            );
                        }
                        if res.clicked() {
                            self.begin(ui.ctx())
                        }
                    }
                }
            });
            ui.add_space(7.)
        }
    }
    pub(super) fn choose(&mut self, ui: &mut Ui) {
        if head(ui, "Create Server", "Back") {
            self.page = Page::Home;
            return;
        }
        panel().show(ui,|ui|{
 ui.set_width(ui.available_width());section(ui,"Server name");field(ui,&mut self.draft.name,"My survival server");
 ui.add_space(5.);section(ui,"Server type");
 let old=self.draft.kind.clone();
 ui.horizontal_wrapped(|ui|{for(i,(label,kinds))in GROUPS.iter().enumerate(){if chip(ui,label,self.group==i){self.group=i;self.draft.kind=kinds[0].to_string();}}});
 ui.add_space(2.);
 ui.horizontal_wrapped(|ui|{for &k in GROUPS[self.group].1{if chip(ui,k,self.draft.kind==k){self.draft.kind=k.to_string();}}});
 if old!=self.draft.kind{self.draft.java=recommended(&self.draft.kind,"");self.local=manual(&self.draft.kind);self.draft.local.clear();self.load_versions(ui.ctx());}
 ui.add_space(4.);ui.separator();
 if !manual(&self.draft.kind){if ui.checkbox(&mut self.local,"Use my own runnable server file").changed(){self.load_versions(ui.ctx())}}
 if self.local{
 ui.label(sub(if self.draft.java_needed(){"Select a trusted runnable JAR or paste its direct HTTPS link. A framework needs a built server JAR."}else{"Choose a trusted Windows x64 server EXE."}));
 ui.horizontal(|ui|{if button(ui,"Browse",false){if let Some(f)=browse_file(){self.draft.local=f}}let hint=if self.draft.java_needed(){"File path or direct HTTPS link"}else{"File path"};field(ui,&mut self.draft.local,hint);});
 }
 let was=self.draft.version.clone();
 ui.columns(2,|cols|{
 let ui=&mut cols[0];section(ui,match self.draft.kind.as_str(){"Canvas"=>"Jenkins build","NeoForge"=>"NeoForge version","Pufferfish"=>"Minecraft branch",_=>"Version"});
 if self.local{field(ui,&mut self.draft.version,"Version label");}
 else if self.feed.is_some(){ui.label(sub("Loading versions…"));}
 else if !self.ver_error.is_empty(){ui.colored_label(RED,&self.ver_error);if button(ui,"Retry",false){self.load_versions(ui.ctx())}}
 else{ComboBox::from_id_salt("versions").width(ui.available_width()-8.).height(240.).selected_text(if was.is_empty(){"Select version"}else{&was}).show_ui(ui,|ui|{
 for v in &self.versions{ui.selectable_value(&mut self.draft.version,v.clone(),v);}
 });}
 if self.draft.version!=was&&!self.local{self.draft.java=recommended(&self.draft.kind,&self.draft.version);}
 let ui=&mut cols[1];if self.draft.java_needed(){section(ui,"Java runtime");java_picker(ui,&mut self.draft);}
 else{section(ui,"Runtime");ui.label(sub("Native Windows x64 • Java is not required"));}
 });
 ui.add_space(4.);
 if matches!(self.draft.kind.as_str(),"Magma"|"Cleanstone"|"Kettle"|"Glowstone"|"LavaBukkit"|"Lava"|"Travertine"){ui.colored_label(AMBER,"Legacy project. Downloads or required libraries may no longer be available.");}
 if !self.local&&matches!(self.draft.kind.as_str(),"Folia"|"SpongeForge"|"SpongeVanilla"|"NeoForge"|"Canvas"|"Velocity"|"Arclight"|"DivineMC"|"Pufferfish"|"Cardboard"){ui.label(sub("This feed can include development builds. Check the selected version before starting."));}
 let name=self.draft.name.trim();let duplicate=self.servers.iter().any(|s|s.c.name.eq_ignore_ascii_case(name));
 if duplicate{ui.colored_label(RED,"That server name is already in use.");}
 if name.chars().count()>56{ui.colored_label(RED,"Keep the server name within 56 characters.");}
 let file=Path::new(&self.draft.local);let ext=if self.draft.java_needed(){"jar"}else{"exe"};
 let by_link=self.draft.java_needed()&&self.draft.local.starts_with("https://")&&self.draft.local.len()>10;let ok=!self.local||by_link||file.is_file()&&file.extension().is_some_and(|s|s.eq_ignore_ascii_case(ext));
 if by_link{ui.label(sub("Only use a public download link from a source you trust. The link is saved until installation succeeds."));}if !ok&&!self.draft.local.is_empty(){ui.colored_label(RED,format!("Choose an existing .{ext} file."));}
 if !name.is_empty()&&!duplicate&&name.chars().count()<=56&&ok&&!self.draft.version.trim().is_empty(){
 ui.horizontal(|ui|{ui.with_layout(Layout::right_to_left(Align::Center),|ui|{if button(ui,"Next   →",true){self.page=Page::Specs}});});}
 });
    }
    pub(super) fn specs(&mut self, ui: &mut Ui) {
        if head(ui, "Server specs", "Back") {
            self.page = Page::Choose;
            return;
        }
        panel().show(ui,|ui|{
 ui.set_width(ui.available_width());ui.label(title(&self.draft.name,21.));ui.label(sub(format!("{}   /   {}",self.draft.kind,self.draft.version)));ui.separator();
 resources(ui,&mut self.draft,self.hardware);
 if !self.draft.props(){ui.colored_label(AMBER,"This software uses its own network settings. Check its bind address and port before allowing connections.");}
 if self.draft.props(){
 ui.horizontal_wrapped(|ui|{ui.checkbox(&mut self.draft.eula,"I agree to the");ui.hyperlink_to("Minecraft EULA","https://www.minecraft.net/eula");});
 ui.label(sub(format!("Local address   127.0.0.1:{}",self.draft.port)));
 }
 ui.add_space(6.);
 ui.horizontal(|ui|{ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
 ui.add_enabled_ui(!self.draft.props()||self.draft.eula,|ui|{if button(ui,"Create Server",true){if let Err(e)=self.create(ui.ctx()){self.status=e.to_string()}}});
 });});
 });
    }
    pub(super) fn java_ui(&mut self, ui: &mut Ui) {
        if head(ui, "Java runtimes", "Back") {
            self.page = Page::Home
        }
        panel().show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.label(sub(
                "Eclipse Temurin for Windows x64. Installed once and shared by your ZenMC servers.",
            ));
            for v in JAVA_VERSIONS {
                let ready = java_path(&self.root, v).exists();
                ui.separator();
                ui.horizontal(|ui| {
                    ui.label(title(&format!("Java {v}"), 16.));
                    if matches!(v, 8 | 17 | 21 | 25) {
                        ui.colored_label(TEAL, "LTS");
                    } else {
                        ui.colored_label(AMBER, "Archived");
                    }
                    if ready {
                        ui.label(sub("Installed"));
                    }
                    let free = self.runtime.lock().unwrap().idle()
                        && self
                            .servers
                            .iter()
                            .all(|s| s.c.java != v || s.live.lock().unwrap().idle());
                    ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                        ui.add_enabled_ui(free, |ui| {
                            if button(ui, if ready { "Reinstall" } else { "Install" }, !ready) {
                                let root = self.root.clone();
                                job(
                                    ui.ctx(),
                                    self.runtime.clone(),
                                    "Requesting Java",
                                    move |l| {
                                        java(&root, v, &|s, f| report(l, s, f), true)?;
                                        Ok(format!("Java {v} installed"))
                                    },
                                )
                            }
                        });
                    });
                });
            }
            feedback(ui, &self.runtime.lock().unwrap());
        });
    }
    pub(super) fn scan_ui(&mut self, ui: &mut Ui) {
        if head(ui, "File integrity", "Back") {
            self.page = Page::Home
        }
        panel().show(ui,|ui|{
 ui.set_width(ui.available_width());feedback(ui,&self.scan.lock().unwrap());
 ui.label(sub("Startup checks ZenMC, managed Java files and installed server folders. World and configuration files are checked for readability. Backups are separate."));
 ui.horizontal_wrapped(|ui|{let free=self.scan.lock().unwrap().idle()&&self.servers.iter().all(|s|s.live.lock().unwrap().idle());ui.add_enabled_ui(free,|ui|{if button(ui,"Scan again",true){self.scan_files(ui.ctx())}});
 if button(ui,"Open data folder",false){explorer(&self.root)}});
 });
    }

    pub(super) fn detail(&mut self, ui: &mut Ui) {
        let i = self.current;
        let c = self.servers[i].c.clone();
        let base = self.servers[i].base.clone();
        let live = self.servers[i].live.clone();
        let dir = base.join("files");
        let (tx, idle, status, col) = {
            let l = live.lock().unwrap();
            let (s, t) = state(&l, &c);
            (l.tx.clone(), l.idle(), s, t)
        };
        ui.horizontal(|ui| {
            if button(ui, "All servers", false) {
                self.page = Page::Home
            }
            ui.label(title(
                &clip(&c.name, if ui.available_width() < 730. { 12 } else { 20 }),
                23.,
            ));
            ui.colored_label(col, status);
            ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                if let Some(ch) = &tx {
                    if button(ui, "Stop", false) {
                        let _ = ch.send(Action::Stop(false));
                    }
                    if button(ui, "Restart", false) {
                        let _ = ch.send(Action::Stop(true));
                    }
                    if ui
                        .add(egui::Button::new(RichText::new("Kill").color(RED)).frame(false))
                        .clicked()
                    {
                        self.confirm = "kill".into();
                    }
                } else if idle && c.ready {
                    let safe = self.scan.lock().unwrap().idle()
                        && self.runtime.lock().unwrap().idle()
                        && !self.closing;
                    ui.add_enabled_ui(safe, |ui| {
                        if button(ui, "Start server", true) {
                            start(
                                self.root.clone(),
                                base.clone(),
                                c.clone(),
                                live.clone(),
                                ui.ctx().clone(),
                            );
                        }
                    });
                } else if idle && button(ui, "Retry install", true) {
                    self.install(i, ui.ctx())
                }
            });
        });
        if self.confirm == "kill" {
            ui.horizontal_wrapped(|ui| {
                ui.colored_label(RED, "Force stop? Unsaved world changes may be lost.");
                if button(ui, "Force stop", false) {
                    if let Some(ch) = &tx {
                        let _ = ch.send(Action::Kill);
                    }
                    self.confirm.clear()
                }
                if button(ui, "Cancel", false) {
                    self.confirm.clear()
                }
            });
        }
        if !c.ready {
            panel().show(ui, |ui| {
                ui.set_width(ui.available_width());
                ui.label(title(&format!("{}   /   {}", c.kind, c.version), 18.));
                feedback(ui, &live.lock().unwrap());
                if button(ui, "Open profile folder", false) {
                    explorer(&base)
                }
                if idle {
                    ui.horizontal_wrapped(|ui| {
                        if button(ui, "Change installation", false) {
                            self.draft = c.clone();
                            self.local = !c.local.is_empty();
                            self.group = GROUPS
                                .iter()
                                .position(|(_, g)| g.contains(&c.kind.as_str()))
                                .unwrap_or(0);
                            self.page = Page::Choose;
                            self.draft.name.push_str(" (new)");
                            self.load_versions(ui.ctx());
                        }
                        if button(ui, "Archive profile", false) {
                            self.archive(i)
                        }
                    });
                }
            });
            return;
        }
        ui.label(sub(format!(
            "{}   /   {}     •     {} GB RAM     •     {} CPU threads",
            c.kind, c.version, c.ram, c.cores
        )));
        ui.separator();
        ui.add_space(5.);
        let w = ui.available_width();
        ui.horizontal_top(|ui|{
 ui.vertical(|ui|{
 ui.set_width(148.);
 for(j,t)in ["Console","Utilization","Files","Network","Backups","Startup","Schedules","Players","Activity","Settings"].iter().enumerate(){
 let selected=self.tab==j;let b=egui::Button::new(RichText::new(*t).color(if selected{TEAL}else{GREY}).font(bold(13.))).fill(if selected{DEEP}else{BG}).corner_radius(8).stroke(Stroke::NONE);
 if ui.add_sized([145.,35.],b).on_hover_cursor(CursorIcon::PointingHand).clicked(){
 if j==2{explorer(&dir)}else{self.tab=j;self.edit=c.clone();self.edit.net(&base);self.confirm.clear();self.refresh_files();}
 }
 }
 });
 ui.vertical(|ui|{
 ui.set_width(w-162.);
 let unlocked=idle&&self.scan.lock().unwrap().idle();
 if self.tab!=0{ui.label(title(["Console","Utilization","Files","Network","Backups","Startup","Schedules","Players","Activity","Settings"][self.tab],21.));}
 {let l=live.lock().unwrap();feedback(ui,&l);}
 match self.tab{
 0=>{
 let l=live.lock().unwrap();
 ui.horizontal(|ui|{
 ui.add(TextEdit::singleline(&mut self.filter).hint_text("Filter console").desired_width(180.).margin(Margin::symmetric(9,6)));
 ui.with_layout(Layout::right_to_left(Align::Center),|ui|{
 if button(ui,"Copy log",false){ui.ctx().copy_text(l.output.iter().cloned().collect::<Vec<_>>().join("\n"))}
 if tx.is_some(){ui.label(sub(format!("{:.0}% CPU   /   {}",l.cpu,bytes(l.rss))));}
 });
 });
 let h=(ui.ctx().screen_rect().height()-368.).max(232.);
 Frame::new().fill(Color32::from_rgb(7,10,12)).inner_margin(13).corner_radius(12).stroke(Stroke::new(1.,LINE)).show(ui,|ui|{
 ui.set_width(ui.available_width());ui.set_min_height(h);
 let rows=l.output.iter().filter(|s|self.filter.is_empty()||s.contains(&self.filter)).collect::<Vec<_>>();
 if rows.is_empty(){ui.label(RichText::new(if self.filter.is_empty(){"Start the server to see its output here."}else{"No matching lines."}).monospace().color(GREY));}
 ui.spacing_mut().item_spacing.y=3.;ScrollArea::both().stick_to_bottom(true).max_height(h).id_salt(("log",i)).show_rows(ui,17.,rows.len(),|ui,range|{
 for row in range{let msg=rows[row];let color=if msg.contains("ERROR")||msg.contains("Exception"){RED}else if msg.contains("WARN"){AMBER}else if msg.starts_with('>')||msg.starts_with("ZenMC"){TEAL}else{Color32::from_rgb(201,211,215)};
 ui.add(egui::Label::new(RichText::new(msg).monospace().size(13.).color(color)).extend());}
 });
 });
 drop(l);
 ui.add_enabled_ui(tx.is_some(),|ui|{ui.horizontal(|ui|{
 let r=ui.add(TextEdit::singleline(&mut self.command).font(egui::TextStyle::Monospace).hint_text("Enter a server command").desired_width((ui.available_width()-110.).max(100.)).margin(Margin::symmetric(10,9)));
 if button(ui,"Send",true)||(r.lost_focus()&&ui.input(|s|s.key_pressed(egui::Key::Enter))){
 if let Some(ch)=&tx{let _=ch.send(Action::Input(std::mem::take(&mut self.command)));}r.request_focus();}
 });});
 }
 1=>{
 let mut l=live.lock().unwrap();
 if !l.scanning&&l.last_disk.is_none_or(|t|t.elapsed().as_secs()>30){
 l.scanning=true;let path=dir.clone();let live=live.clone();let ctx=ui.ctx().clone();
 thread::spawn(move||{let size=measure(&path);let mut l=live.lock().unwrap();match size{Ok(v)=>l.disk=v,Err(e)=>l.problem=e.to_string()}l.scanning=false;l.last_disk=Some(Instant::now());drop(l);ctx.request_repaint();});
 }
 let tps=l.tps.filter(|(_,t)|t.elapsed().as_secs()<45).map(|(v,_)|format!("{v:.2}")).unwrap_or("Unavailable".into());
 let ram=l.rss as f32/(c.ram.max(1)as f32*1073741824.);
 for (idx,pair) in [
 [("Memory",format!("{} / {} GB",bytes(l.rss),c.ram),ram),("CPU",format!("{:.1}% / {} threads",l.cpu,c.cores),l.cpu/100.)],
 [("Server files",bytes(l.disk),0.),("Live TPS",tps,0.)]].iter().enumerate(){
 ui.columns(2,|cols|{for (col,(label,val,f))in cols.iter_mut().zip(pair){panel().show(col,|ui|{ui.set_width(ui.available_width());ui.label(sub(*label));ui.label(title(val,17.));if idx==0{bar(ui,*f,TEAL)}});}});
 }
 panel().show(ui,|ui|{
 ui.set_width(ui.available_width());ui.horizontal(|ui|{ui.colored_label(TEAL,"CPU");ui.colored_label(AMBER,"Memory");if let Some(t)=l.started{ui.label(sub(format!("Uptime   {}m {}s",t.elapsed().as_secs()/60,t.elapsed().as_secs()%60)));}});
 let(r,_)=ui.allocate_exact_size(vec2(ui.available_width(),105.),Sense::hover());for j in 0..=4{let y=r.top()+r.height()*j as f32/4.;ui.painter().hline(r.x_range(),y,Stroke::new(1.,LINE));}
 if l.history.len()>1{for axis in 0..2{let pts=l.history.iter().enumerate().map(|(i,(cpu,ram))|Pos2::new(r.left()+r.width()*i as f32/(l.history.len()-1)as f32,r.bottom()-r.height()*(if axis==0{*cpu}else{*ram}).clamp(0.,100.)/100.)).collect();ui.painter().add(Shape::line(pts,Stroke::new(2.,if axis==0{TEAL}else{AMBER})));}}
 });
 ui.label(sub("Memory shows process RAM against the configured limit. Java heap excludes JVM overhead. TPS requires compatible console output."));
 }
 3=>{panel().show(ui,|ui|{ui.set_width(ui.available_width());
 if !c.props(){ui.label(sub("This software uses its own network configuration. Open Files to edit the generated configuration."));if button(ui,"Open Files",true){explorer(&dir)}return}
 section(ui,"Bind address");
 ui.horizontal_wrapped(|ui|{for(addr,label)in [("127.0.0.1","Localhost"),("0.0.0.0","All interfaces")]{if chip(ui,label,self.edit.host==addr){self.edit.host=addr.into()}}});
 if self.edit.host=="0.0.0.0"{ui.colored_label(AMBER,"Other devices may connect if your firewall allows it.");}
 section(ui,"Server port");ui.add(egui::DragValue::new(&mut self.edit.port).range(1..=65535));
 ui.label(sub(format!("server.properties     {}:{}",self.edit.host,self.edit.port)));
 ui.horizontal_wrapped(|ui|{
 if button(ui,"Reload",false){self.edit.net(&base)}
 if button(ui,"Copy local address",false){ui.ctx().copy_text(format!("127.0.0.1:{}",self.edit.port));}
 });
 self.apply(ui,unlocked,true);
 });}
 4=>{ui.horizontal_wrapped(|ui|{
 ui.add_enabled_ui(unlocked,|ui|{if button(ui,"Create backup",true){let base=base.clone();job(ui.ctx(),live.clone(),"Creating backup",move|_|{let name=backup(&base)?;activity(&base,"Backup created");Ok(format!("Saved {name}"))});}});
 if button(ui,"Open folder",false){explorer(&base.join("backups"))}
 if button(ui,"Refresh",false){self.refresh_files()}
 });
 if !unlocked{ui.label(sub("Stop the server and wait for file checks before backing up or restoring."));}
 if self.backups.is_empty(){ui.label(sub("No backups yet."));}
 for(name,size)in &self.backups{
 let time=name.trim_start_matches("snapshot-").trim_end_matches(".zip").parse::<u64>().ok().map(|n|date(n/1000)).unwrap_or_else(||name.clone());
 ui.separator();ui.horizontal_wrapped(|ui|{ui.label(time);ui.label(sub(bytes(*size)));
 ui.add_enabled_ui(unlocked,|ui|{if button(ui,"Restore",false){self.confirm=name.clone();}});});
 if self.confirm==*name{ui.label(sub("Restore this copy? The current folder will be kept in the profile."));ui.horizontal(|ui|{
 if button(ui,"Confirm restore",true){let name=name.clone();let c=c.clone();let b=base.clone();self.confirm.clear();job(ui.ctx(),live.clone(),"Restoring backup",move|l|{restore(&b,&name,&c)?;activity(&b,"Restored backup");l.lock().unwrap().last_disk=None;Ok("Restored. Previous files kept in the profile folder.".into())});}
 if button(ui,"Cancel",false){self.confirm.clear()}
 });}
 }}
 5=>{panel().show(ui,|ui|{ui.set_width(ui.available_width());if c.java_needed(){section(ui,"Java runtime");java_picker(ui,&mut self.edit);ui.label(sub("Install a missing version in Java runtimes before starting."));}
 section(ui,"Additional server arguments");field(ui,&mut self.edit.args,"Space-separated arguments");
 ui.checkbox(&mut self.edit.poll,"Request TPS every 15 seconds using the tps command");
 ui.label(sub(format!("Launch file   {}",c.entry)));self.apply(ui,unlocked,false);});}
 6=>{panel().show(ui,|ui|{ui.set_width(ui.available_width());ui.checkbox(&mut self.edit.planner,"Run a repeating console command");section(ui,"Command");field(ui,&mut self.edit.task,"save-all");section(ui,"Interval in minutes");ui.add(egui::DragValue::new(&mut self.edit.every).range(1..=10080));ui.label(sub("The timer starts with this server and runs while ZenMC is open."));self.apply(ui,unlocked,false);});}
 7=>{panel().show(ui,|ui|{ui.set_width(ui.available_width());ui.label(sub("Send supported player commands to the running server. Results appear in Console."));field(ui,&mut self.player,"Player name");
 ui.horizontal_wrapped(|ui|{for(label,cmd)in [("List players","list"),("Allow","whitelist add"),("Remove","whitelist remove"),("Operator","op"),("Revoke","deop"),("Kick","kick"),("Ban","ban"),("Unban","pardon")]{
 let ok=tx.is_some()&&(cmd=="list"||(!self.player.trim().is_empty()&&!self.player.contains(char::is_whitespace)));
 ui.add_enabled_ui(ok,|ui|{if button(ui,label,false){if let Some(ch)=&tx{let _=ch.send(Action::Input(if cmd=="list"{cmd.into()}else{format!("{cmd} {}",self.player)}));self.tab=0;}}});
 }});
 });}
 8=>{if button(ui,"Refresh",false){self.refresh_files()}for line in self.events.lines().rev().take(150){ui.label(RichText::new(line).monospace().size(13.).color(GREY));}}
 _=>{panel().show(ui,|ui|{ui.set_width(ui.available_width());section(ui,"Server name");field(ui,&mut self.edit.name,"Server name");resources(ui,&mut self.edit,self.hardware);self.apply(ui,unlocked,false);
 ui.separator();ui.horizontal_wrapped(|ui|{if button(ui,"Open profile folder",false){explorer(&base)}
 ui.add_enabled_ui(unlocked,|ui|{if button(ui,"Archive server",false){self.confirm="archive".into();}
 if self.confirm=="archive"&&button(ui,"Confirm archive",false){self.archive(i)}});});
 if self.confirm=="archive"{ui.label(sub("Removes the server from Home and keeps its files in the archive folder."));}
 });}
 }
 });
 });
    }
    fn apply(&mut self, ui: &mut Ui, unlocked: bool, net: bool) {
        if !unlocked {
            ui.label(sub(
                "Stop this server and wait for file checks before saving changes.",
            ));
        }
        ui.add_enabled_ui(unlocked, |ui| {
            if button(ui, "Save changes", true) {
                let i = self.current;
                let conflict =
                    self.servers.iter().enumerate().any(|(j, s)| {
                        j != i && s.c.name.eq_ignore_ascii_case(self.edit.name.trim())
                    });
                let s = &mut self.servers[i];
                let mut c = self.edit.clone();
                c.name = c.name.trim().to_string();
                let result = (|| -> Result<()> {
                    ensure!(
                        !c.name.is_empty() && !conflict && c.name.chars().count() <= 56,
                        "Use a unique server name of 1–56 characters."
                    );
                    if net {
                        c.set_net(&s.base)?
                    } else {
                        c.net(&s.base)
                    }
                    c.save(&s.base)?;
                    activity(&s.base, "Settings saved");
                    s.c = c;
                    Ok(())
                })();
                let mut l = s.live.lock().unwrap();
                match result {
                    Ok(()) => {
                        l.problem.clear();
                        l.note = "Settings saved".into()
                    }
                    Err(e) => l.problem = e.to_string(),
                }
            }
        });
    }
    fn archive(&mut self, i: usize) {
        let b = &self.servers[i].base;
        let dest = self.root.join("archive");
        if let Err(e) = fs::create_dir_all(&dest)
            .and_then(|_| fs::rename(b, dest.join(format!("server-{}", stamp()))))
        {
            self.status = e.to_string();
            return;
        }
        self.servers.remove(i);
        self.page = Page::Home;
    }
}
