#![windows_subsystem = "windows"]
//! Ses Masası: her programın sesi ayrı sürgüde, düzenler tek tıkta.

mod masa;

use corseus_ortak::{
    depo::Depo,
    dil::iki,
    egui::{self, pos2, vec2, Align2, Color32, CursorIcon, Id, Key, Rect, RichText, ScrollArea, Sense, Stroke, TextureHandle, Ui, UiBuilder, WidgetInfo},
    ikif,
    kabuk::{self, Bilgi, Kabuk, Uygulama},
    tema::{self, ikon, kalin, yazi, Tur},
    ton,
};
use masa::{Durum, Emir, Kanal, Kural, ANA, SISTEM};
use serde::{Deserialize, Serialize};
use std::{
    collections::HashMap,
    sync::{
        mpsc::{channel, Sender},
        Arc, Mutex,
    },
};

static BILGI: Bilgi = Bilgi {
    kimlik: "SesMasasi",
    ad: ("Ses Masası", "Sound Desk"),
    surum: env!("CARGO_PKG_VERSION"),
    simge: include_bytes!(concat!(env!("OUT_DIR"), "/simge64.rgba")),
    takim: [0x262220, 0x1D1A18, 0x34302D, 0x413C38, 0x4F4944, 0xF5EFE4, 0xB9AFA3, 0xE0483C, 0xEE6A5C, 0xFFB3A6, 0x2A100C],
    boy: [900.0, 600.0],
    en_az: [620.0, 500.0],
    tepsili: true,
    yazilar: &[],
};

#[derive(Serialize, Deserialize, Clone, Default)]
struct Duzen {
    ad: String,
    ana: Option<f32>,
    /// anahtar → (düzey, sustu)
    l: HashMap<String, (f32, bool)>,
}
#[derive(Serialize, Deserialize, Clone)]
#[serde(default)]
struct Ayar {
    hatirla: bool,
    hafiza: HashMap<String, (f32, bool)>,
    duzenler: Vec<Duzen>,
    once: Option<String>,
    kisma: f32,
}
impl Default for Ayar {
    fn default() -> Self {
        Ayar { hatirla: true, hafiza: HashMap::new(), duzenler: vec![], once: None, kisma: 0.3 }
    }
}

struct Program {
    d: Depo<Ayar>,
    durum: Arc<Mutex<Durum>>,
    emir: Sender<Emir>,
    is: Option<std::thread::JoinHandle<()>>,
    simge: HashMap<String, TextureHandle>,
    /// Sürüklenirken parmağın dediği geçerli; ses motorunun gecikmesi düğmeyi titretmesin.
    elde: HashMap<String, (f32, std::time::Instant)>,
    yeni_ad: Option<String>,
    odak: bool,
    sil: usize,
}

fn main() {
    kabuk::calistir(&BILGI, |k| {
        let durum = Arc::new(Mutex::new(Durum::default()));
        let (emir, al) = channel();
        let (d, c, h, y) = (durum.clone(), k.ctx.clone(), k.sahip, k.veri.join("kisik.json"));
        let mut p = Program {
            d: Depo::ac(k.veri.join("secim.json")),
            durum,
            emir,
            is: None,
            simge: HashMap::new(),
            elde: HashMap::new(),
            yeni_ad: None,
            odak: false,
            sil: 0,
        };
        p.kural();
        p.is = Some(std::thread::spawn(move || masa::calis(d, al, h, c, y)));
        p
    });
}
impl Program {
    fn kural(&self) {
        let a = &*self.d;
        let hafiza = if a.hatirla { a.hafiza.clone() } else { HashMap::new() };
        let _ = self.emir.send(Emir::Kur(Kural { hafiza, once: a.once.clone(), kisma: a.kisma }));
    }
    fn sakla(&mut self, a: &str, v: f32, s: bool) {
        if a != ANA && self.d.hatirla {
            self.d.yaz().hafiza.insert(a.into(), (v, s));
            self.kural();
        }
    }
    fn ses(&mut self, k: &Kanal, v: f32) {
        let v = v.clamp(0.0, 1.0);
        self.elde.insert(k.anahtar.clone(), (v, std::time::Instant::now()));
        let _ = self.emir.send(Emir::Ses(k.anahtar.clone(), v));
        // Sustur açıkken sürgü yukarı itilirse ses gelsin.
        if k.sus && v > 0.0 {
            let _ = self.emir.send(Emir::Sus(k.anahtar.clone(), false));
        }
        self.sakla(&k.anahtar, v, k.sus && v == 0.0);
    }
    fn uygula(&mut self, i: usize, k: &mut Kabuk) {
        let z = self.d.duzenler[i].clone();
        let kanallar = self.durum.lock().unwrap().kanallar.clone();
        if let Some(v) = z.ana {
            let _ = self.emir.send(Emir::Ses(ANA.into(), v));
        }
        for (a, (v, s)) in &z.l {
            let _ = self.emir.send(Emir::Ses(a.clone(), *v));
            let _ = self.emir.send(Emir::Sus(a.clone(), *s));
            if self.d.hatirla {
                self.d.yaz().hafiza.insert(a.clone(), (*v, *s));
            }
        }
        self.kural();
        self.elde.clear();
        let n = kanallar.iter().filter(|k| z.l.contains_key(&k.anahtar)).count();
        k.soyle(ikif!("{} düzeni kuruldu: {n} program ayarlandı.", "{} is on: {n} apps set.", z.ad));
    }
    fn simge(&mut self, ui: &Ui, a: &str) -> Option<TextureHandle> {
        if !self.simge.contains_key(a) {
            let r = self.durum.lock().unwrap().simgeler.get(a).cloned()?;
            self.simge.insert(a.into(), ui.ctx().load_texture(a, r, egui::TextureOptions::LINEAR));
        }
        self.simge.get(a).filter(|t| t.size()[0] > 1).cloned()
    }

    fn kanal(&mut self, ui: &mut Ui, r: Rect, n: &Kanal, k: &mut Kabuk) {
        let ana = n.anahtar == ANA;
        let ad = match n.anahtar.as_str() {
            ANA => iki("Ana ses", "Main volume").to_string(),
            SISTEM => iki("Windows sesleri", "System sounds").into(),
            _ => n.ad.clone(),
        };
        let p = ui.painter().clone();
        p.rect_filled(r, 10.0, if ana { ton::kart2() } else { ton::kart() });
        let orta = r.center().x;
        // Simge ve ad
        let sk = Rect::from_center_size(pos2(orta, r.top() + 30.0), vec2(32.0, 32.0));
        match self.simge(ui, &n.anahtar) {
            Some(t) => drop(p.image(t.id(), sk, Rect::from_min_max(pos2(0.0, 0.0), pos2(1.0, 1.0)), if n.sus { Color32::WHITE.gamma_multiply(0.4) } else { Color32::WHITE })),
            None => {
                p.rect_filled(sk, 8.0, if ana { ton::bakir() } else { ton::kenar() });
                p.text(sk.center(), Align2::CENTER_CENTER, if ana || n.anahtar == SISTEM { ikon::SES.to_string() } else { ad.chars().next().unwrap_or('?').to_string() }, if ana || n.anahtar == SISTEM { tema::simge_yazi(16.0) } else { kalin(16.0) }, if ana { ton::ustunde(ton::bakir()) } else { ton::yazi() });
            }
        }
        let mut is = egui::text::LayoutJob::simple_singleline(ad.clone(), kalin(13.5), ton::yazi());
        is.wrap = egui::text::TextWrapping::truncate_at_width(r.width() - 14.0);
        let g = p.layout_job(is);
        p.galley(pos2(orta - g.size().x / 2.0, r.top() + 53.0), g, ton::yazi());

        // Sürgü
        let yol = Rect::from_min_max(pos2(orta - 34.0, r.top() + 90.0), pos2(orta + 34.0, r.bottom() - 84.0));
        let c = ui.interact(yol.expand2(vec2(8.0, 12.0)), Id::new(("surgu", &n.anahtar)), Sense::click_and_drag()).on_hover_cursor(CursorIcon::PointingHand);
        let mut v = match self.elde.get(&n.anahtar) {
            Some((v, t)) if c.dragged() || t.elapsed().as_millis() < 350 => *v,
            _ => n.ses,
        };
        let ilk = v;
        if c.dragged() || c.clicked() {
            c.request_focus();
            if let Some(f) = c.interact_pointer_pos() {
                v = ((yol.bottom() - f.y) / yol.height()).clamp(0.0, 1.0);
            }
        }
        if c.double_clicked() {
            v = 1.0;
        }
        if c.hovered() {
            let s = ui.input_mut(|i| std::mem::take(&mut i.smooth_scroll_delta.y));
            v += s * 0.0008;
        }
        if c.has_focus() {
            ui.memory_mut(|m| m.set_focus_lock_filter(c.id, egui::EventFilter { vertical_arrows: true, ..Default::default() }));
            ui.input(|i| {
                v += 0.02 * (i.num_presses(Key::ArrowUp) as f32 - i.num_presses(Key::ArrowDown) as f32);
                v += 0.1 * (i.num_presses(Key::PageUp) as f32 - i.num_presses(Key::PageDown) as f32);
            });
        }
        let v = v.clamp(0.0, 1.0);
        if (v - ilk).abs() > 0.0005 || (c.dragged() && v != n.ses) {
            self.ses(n, v);
        }
        c.widget_info(|| WidgetInfo::slider(true, v as f64 * 100.0, &ad));
        // Çentikler
        for i in 0..=10 {
            let y = yol.bottom() - yol.height() * i as f32 / 10.0;
            let u = if i % 5 == 0 { 9.0 } else { 5.0 };
            p.hline(orta - 26.0 - u..=orta - 26.0, y, Stroke::new(1.0_f32, ton::sonuk().gamma_multiply(0.6)));
        }
        p.rect_filled(Rect::from_center_size(yol.center(), vec2(7.0, yol.height() + 8.0)), 3.5, ton::yan());
        // Ses göstergesi: sürgünün sağında ışıklar.
        let mut isik = egui::Mesh::default();
        let adet = ((yol.height() / 9.0) as usize).max(4);
        for i in 0..adet {
            let y = yol.bottom() - (i as f32 + 0.5) * yol.height() / adet as f32;
            let o = i as f32 / adet as f32;
            let renk = if o > 0.88 { Color32::from_rgb(226, 72, 60) } else if o > 0.7 { Color32::from_rgb(240, 178, 62) } else { Color32::from_rgb(92, 190, 122) };
            isik.add_colored_rect(Rect::from_center_size(pos2(orta + 33.0, y), vec2(9.0, 5.0)), if !n.sus && n.tepe > o + 0.02 { renk } else { ton::yan() });
        }
        p.add(isik);        // Başlık
        let y = yol.bottom() - yol.height() * v;
        let b = Rect::from_center_size(pos2(orta, y), vec2(42.0, 22.0));
        p.rect_filled(b.translate(vec2(0.0, 3.0)), 4.0, Color32::from_black_alpha(90));
        p.rect_filled(b, 4.0, if n.sus { ton::sonuk() } else { Color32::from_rgb(242, 233, 218) });
        p.hline(b.x_range(), y, Stroke::new(3.0_f32, ton::bakir()));
        if c.has_focus() {
            p.rect_stroke(b.expand(3.0), 6.0, Stroke::new(2.0_f32, ton::acik()));
        }
        p.text(pos2(orta, r.bottom() - 60.0), Align2::CENTER_CENTER, format!("{:.0}", v * 100.0), kalin(18.0), if n.sus { ton::sonuk() } else { ton::yazi() });

        // Alt düğmeler
        let en = if ana || n.anahtar == SISTEM { 40.0 } else { 84.0 };
        let mut alt = ui.new_child(UiBuilder::new().max_rect(Rect::from_center_size(pos2(orta, r.bottom() - 26.0), vec2(en, 38.0))).layout(egui::Layout::left_to_right(egui::Align::Center)));
        alt.spacing_mut().item_spacing.x = 6.0;
        let ipucu = if n.sus { ikif!("{ad}: sesi aç", "{ad}: unmute") } else { ikif!("{ad}: sustur", "{ad}: mute") };
        if tema::ikon_dugme(&mut alt, if n.sus { ikon::KAPAT } else { ikon::SES }, &ipucu, Tur::Yan, 38.0, n.sus).clicked() {
            let _ = self.emir.send(Emir::Sus(n.anahtar.clone(), !n.sus));
            self.sakla(&n.anahtar, v, !n.sus);
        }
        if en > 50.0 {
            let once = self.d.once.as_deref() == Some(&n.anahtar);
            let ipucu = if once { ikif!("{ad}: önceliği kaldır", "{ad}: remove priority") } else { ikif!("{ad} ses çıkarınca ötekileri kıs", "Lower the others when {ad} makes sound") };
            if tema::ikon_dugme(&mut alt, ikon::IGNE, &ipucu, Tur::Yan, 38.0, once).clicked() {
                self.d.yaz().once = (!once).then(|| n.anahtar.clone());
                self.kural();
                k.soyle(if once { iki("Öncelik kaldırıldı.", "Priority removed.").to_string() } else { ikif!("{ad} ses çıkarınca ötekiler kısılacak.", "Others will get quieter when {ad} makes sound.") });
            }
        }
    }

    fn duzenler(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        ui.set_height(38.0);
        ui.horizontal_centered(|ui| {
            ui.spacing_mut().item_spacing.x = 8.0;
            ui.label(RichText::new(iki("Düzenler", "Scenes")).font(kalin(14.5)).color(ton::sonuk()));
            let mut kur: Option<usize> = None;
            for i in 0..self.d.duzenler.len() {
                let z = &self.d.duzenler[i];
                // Şu anki sesler bu düzene uyuyorsa düğmesi yanar.
                let uyar = {
                    let d = self.durum.lock().unwrap();
                    let e: Vec<_> = d.kanallar.iter().filter_map(|k| z.l.get(&k.anahtar).map(|v| (k, v))).collect();
                    !e.is_empty() && e.iter().all(|(k, v)| (k.ses - v.0).abs() < 0.015 && k.sus == v.1) && z.ana.zip(d.ana.as_ref()).is_none_or(|(a, b)| (a - b.ses).abs() < 0.015)
                };
                let c = kabuk::cip(ui, &z.ad.clone(), uyar, 34.0);
                let c = c.on_hover_text(iki("Sağ tıkla: sil", "Right-click: delete"));
                if c.clicked() {
                    kur = Some(i);
                }
                if c.secondary_clicked() {
                    self.sil = i;
                    k.sor(1, iki("Düzen silinsin mi?", "Delete this scene?"), ikif!("{} düzeni silinir, sesler değişmez.", "{} will be deleted. Volumes stay the same.", self.d.duzenler[i].ad), iki("Sil", "Delete"));
                }
            }
            if let Some(i) = kur {
                self.uygula(i, k);
            }
            if let Some(ad) = &mut self.yeni_ad {
                let c = tema::kutu(ui, Id::new("duzen_ad"), ad, iki("Adı: Oyun, Gece…", "Name: Game, Night…"), 190.0, 24);
                if std::mem::take(&mut self.odak) {
                    c.request_focus();
                }
                let tamam = c.lost_focus() && ui.input(|i| i.key_pressed(Key::Enter));
                let iptal = ui.input(|i| i.key_pressed(Key::Escape));
                let tamam = tema::dugme(ui, ikon::KAYDET, iki("Sakla", "Save"), Tur::Ana, 34.0, 0.0).clicked() || tamam;
                if iptal {
                    self.yeni_ad = None;
                } else if tamam {
                    let ad = self.yeni_ad.take().unwrap_or_default().trim().to_string();
                    if ad.is_empty() {
                        self.yeni_ad = Some(ad);
                        self.odak = true;
                    } else {
                        let d = self.durum.lock().unwrap();
                        let z = Duzen { ad: ad.clone(), ana: d.ana.as_ref().map(|a| a.ses), l: d.kanallar.iter().map(|k| (k.anahtar.clone(), (k.ses, k.sus))).collect() };
                        drop(d);
                        let l = &mut self.d.yaz().duzenler;
                        match l.iter_mut().find(|e| e.ad.to_lowercase() == ad.to_lowercase()) {
                            Some(e) => *e = z,
                            None => l.push(z),
                        }
                        k.soyle(ikif!("{ad} düzeni saklandı.", "{ad} saved."));
                    }
                }
            } else if self.d.duzenler.len() < 8 && tema::dugme(ui, ikon::EKLE, iki("Bu düzeni sakla", "Save this scene"), Tur::Yan, 34.0, 0.0).clicked() {
                self.yeni_ad = Some(String::new());
                self.odak = true;
            }
        });
    }
}

impl Uygulama for Program {
    fn her_kare(&mut self, k: &mut Kabuk) {
        self.d.tik(&k.ctx);
        if k.cevap(1) && self.sil < self.d.duzenler.len() {
            let i = self.sil;
            self.d.yaz().duzenler.remove(i);
        }
    }
    fn ciz(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let r = ui.max_rect().shrink2(vec2(20.0, 16.0));
        let (kanallar, ana, kisik, okundu) = {
            let d = self.durum.lock().unwrap();
            (d.kanallar.clone(), d.ana.clone(), d.kisik, d.okundu)
        };
        ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_min_size(r.min, vec2(r.width(), 40.0))), |ui| {
            ui.horizontal_centered(|ui| {
                ui.label(RichText::new(iki("Ses masası", "Sound desk")).font(kalin(23.0)));
                if kisik {
                    ui.add_space(10.0);
                    ui.label(RichText::new(iki("Ötekiler kısıldı", "Others are lowered")).font(kalin(14.0)).color(ton::parlama()));
                }
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| k.ayar_dugmesi(ui, 36.0));
            });
        });
        let alan = Rect::from_min_max(pos2(r.left(), r.top() + 52.0), pos2(r.right(), r.bottom() - 52.0));
        ui.allocate_new_ui(UiBuilder::new().max_rect(Rect::from_min_max(pos2(r.left(), r.bottom() - 38.0), r.max)), |ui| {
            ScrollArea::horizontal().id_salt("duzen").auto_shrink([false, false]).scroll_bar_visibility(egui::scroll_area::ScrollBarVisibility::AlwaysHidden).show(ui, |ui| self.duzenler(ui, k));
        });
        const EN: f32 = 118.0;
        let mut sol = alan.left();
        if let Some(a) = &ana {
            self.kanal(ui, Rect::from_min_size(alan.min, vec2(EN, alan.height() - if (EN + 10.0) * kanallar.len() as f32 > alan.width() - EN - 18.0 { 12.0 } else { 0.0 })), a, k);
            sol += EN + 18.0;
        }
        let sag = Rect::from_min_max(pos2(sol, alan.top()), alan.max);
        if kanallar.iter().all(|n| n.anahtar == SISTEM) && okundu {
            let (a, m) = if ana.is_none() {
                (iki("Ses aygıtı yok", "No sound device"), iki("Hoparlör ya da kulaklık takılınca masa burada açılır.", "Plug in speakers or headphones and the desk appears here."))
            } else {
                (iki("Şu an ses çıkaran program yok", "No app is making sound"), iki("Müzik, oyun ya da video aç; sürgüsü burada belirir.", "Open music, a game or a video and its fader appears here."))
            };
            let o = Rect::from_min_max(pos2(sag.left() + if kanallar.is_empty() { 0.0 } else { EN + 10.0 }, sag.top()), sag.max);
            let mut u = ui.new_child(UiBuilder::new().max_rect(o));
            kabuk::bos(&mut u, ikon::SES, a, m);
        }
        let mut u = ui.new_child(UiBuilder::new().max_rect(sag));
        ScrollArea::horizontal().id_salt("masa").auto_shrink([false, false]).show(&mut u, |ui| {
            let n = kanallar.len() as f32;
            let (q, _) = ui.allocate_exact_size(vec2((EN + 10.0) * n, sag.height() - if (EN + 10.0) * n > sag.width() { 12.0 } else { 0.0 }), Sense::hover());
            for (i, n) in kanallar.iter().enumerate() {
                let r = Rect::from_min_size(pos2(q.left() + (EN + 10.0) * i as f32, q.top()), vec2(EN, q.height()));
                if r.intersects(ui.clip_rect()) {
                    self.kanal(ui, r, n, k);
                }
            }
        });
    }
    fn ayarlar(&mut self, ui: &mut Ui, k: &mut Kabuk) {
        let mut h = self.d.hatirla;
        if kabuk::satir_anahtar(ui, &mut h, iki("Sesleri hatırla", "Remember volumes"), iki("Program yeniden açılınca senin verdiğin sesle başlar.", "Apps start again at the volume you gave them.")) {
            self.d.yaz().hatirla = h;
            self.kural();
        }
        ui.add_space(6.0);
        ui.label(RichText::new(ikif!("Öncelikli program konuşurken ötekiler %{:.0} sese iner", "Others drop to {:.0}% while the priority app makes sound", self.d.kisma * 100.0)).font(yazi(14.5)));
        let mut v = self.d.kisma * 100.0;
        ui.spacing_mut().slider_width = ui.available_width() - 20.0;
        let c = ui.add(egui::Slider::new(&mut v, 0.0..=90.0).step_by(5.0).show_value(false));
        c.widget_info(|| WidgetInfo::slider(true, v as f64, iki("Kısma düzeyi", "Lowered level")));
        if c.changed() {
            self.d.yaz().kisma = v / 100.0;
            self.kural();
        }
        ui.add_space(8.0);
        if !self.d.hafiza.is_empty() && tema::dugme(ui, ikon::SIL, iki("Hatırlanan sesleri unut", "Forget remembered volumes"), Tur::Yan, 34.0, 0.0).clicked() {
            self.d.yaz().hafiza.clear();
            self.kural();
            k.soyle(iki("Unutuldu. Şu anki sesler değişmedi.", "Forgotten. Current volumes did not change."));
        }
    }
    fn birak(&mut self) {
        self.d.simdi();
    }
}
impl Drop for Program {
    fn drop(&mut self) {
        // Kısılmış sesler asıl düzeyine dönsün.
        let _ = self.emir.send(Emir::Bitir);
        if let Some(i) = self.is.take() {
            let _ = i.join();
        }
    }
}