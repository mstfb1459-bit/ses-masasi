//! Windows'un ses oturumları: ayrı iş parçacığında okunur, ayarlanır.

use corseus_ortak::{
    egui::{ColorImage, Context},
    menu::{Nesne, P},
    surec,
};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{
        mpsc::{Receiver, RecvTimeoutError},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};
use windows_sys::{
    core::{GUID, HRESULT},
    Win32::System::Com::{CoCreateInstance, CoInitializeEx, CoTaskMemFree, CLSCTX_ALL, COINIT_MULTITHREADED},
};

const SINIF: GUID = GUID::from_u128(0xbcde0395_e52f_467c_8e3d_c4579291692e);
const I_SAYICI: GUID = GUID::from_u128(0xa95664d2_9614_4f35_a746_de8db63617e6);
const I_ANA: GUID = GUID::from_u128(0x5cdf2c82_841e_4546_9722_0cf74078229a);
const I_TEPE: GUID = GUID::from_u128(0xc02216f6_8c67_4b5b_9d00_d008e73e0064);
const I_YONETICI: GUID = GUID::from_u128(0x77aa99a0_1bd6_484f_8bc7_2c654c9a9b6f);
const I_OTURUM: GUID = GUID::from_u128(0xbfb7ff88_7239_4fc9_8fa2_07c950be9c6d);
const I_SES: GUID = GUID::from_u128(0x87ce5498_68d6_44e5_9215_6da47ef883d8);

pub const SISTEM: &str = "*sistem";
pub const ANA: &str = "*ana";

type Al = unsafe extern "system" fn(P, *mut P) -> HRESULT;
type AlF = unsafe extern "system" fn(P, *mut f32) -> HRESULT;
type AlI = unsafe extern "system" fn(P, *mut i32) -> HRESULT;
type VerF = unsafe extern "system" fn(P, f32, *const GUID) -> HRESULT;
type VerI = unsafe extern "system" fn(P, i32, *const GUID) -> HRESULT;

fn nesne(k: HRESULT, p: P) -> Option<Nesne> {
    (k >= 0 && !p.is_null()).then(|| Nesne(p))
}
unsafe fn sor(n: &Nesne, i: &GUID) -> Option<Nesne> {
    unsafe {
        let f: unsafe extern "system" fn(P, *const GUID, *mut P) -> HRESULT = n.islev(0);
        let mut p = null_mut();
        nesne(f(n.0, i, &mut p), p)
    }
}
unsafe fn etkin(d: &Nesne, i: &GUID) -> Option<Nesne> {
    unsafe {
        let f: unsafe extern "system" fn(P, *const GUID, u32, P, *mut P) -> HRESULT = d.islev(3);
        let mut p = null_mut();
        nesne(f(d.0, i, CLSCTX_ALL, null_mut(), &mut p), p)
    }
}
unsafe fn al(n: &Nesne, no: usize) -> Option<Nesne> {
    unsafe {
        let f: Al = n.islev(no);
        let mut p = null_mut();
        nesne(f(n.0, &mut p), p)
    }
}
unsafe fn alf(n: &Nesne, no: usize) -> f32 {
    unsafe {
        let f: AlF = n.islev(no);
        let mut v = 0.0;
        f(n.0, &mut v);
        v
    }
}
unsafe fn ali(n: &Nesne, no: usize) -> i32 {
    unsafe {
        let f: AlI = n.islev(no);
        let mut v = 0;
        f(n.0, &mut v);
        v
    }
}
unsafe fn metin(n: &Nesne, no: usize) -> String {
    unsafe {
        let f: unsafe extern "system" fn(P, *mut *mut u16) -> HRESULT = n.islev(no);
        let mut p = null_mut();
        if f(n.0, &mut p) < 0 || p.is_null() {
            return String::new();
        }
        let b = (0..).take_while(|i| *p.add(*i) != 0).count();
        let s = String::from_utf16_lossy(std::slice::from_raw_parts(p, b));
        CoTaskMemFree(p.cast());
        s
    }
}

struct Oturum {
    kimlik: String,
    anahtar: String,
    yol: PathBuf,
    ses: Nesne,
    tepe: Nesne,
    kontrol: Nesne,
}
impl Oturum {
    fn duzey(&self) -> f32 {
        unsafe { alf(&self.ses, 4) }
    }
    fn sus(&self) -> bool {
        unsafe { ali(&self.ses, 6) != 0 }
    }
    fn duzey_ver(&self, v: f32) {
        unsafe {
            let f: VerF = self.ses.islev(3);
            f(self.ses.0, v.clamp(0.0, 1.0), null());
        }
    }
    fn sus_ver(&self, a: bool) {
        unsafe {
            let f: VerI = self.ses.islev(5);
            f(self.ses.0, a as i32, null());
        }
    }
}

struct Ana {
    kimlik: String,
    ses: Nesne,
    tepe: Nesne,
}

#[derive(Clone)]
pub struct Kanal {
    pub anahtar: String,
    pub ad: String,
    pub ses: f32,
    pub sus: bool,
    /// Işığın boyu, 0-1.
    pub tepe: f32,
}

#[derive(Default)]
pub struct Durum {
    pub kanallar: Vec<Kanal>,
    pub ana: Option<Kanal>,
    pub simgeler: HashMap<String, ColorImage>,
    pub kisik: bool,
    pub okundu: bool,
}

pub enum Emir {
    Ses(String, f32),
    Sus(String, bool),
    Kur(Kural),
    Bitir,
}
#[derive(Clone, Default)]
pub struct Kural {
    /// Programın saklanan sesi; program her açılışında uygulanır.
    pub hafiza: HashMap<String, (f32, bool)>,
    /// Konuşunca ötekileri kısan program.
    pub once: Option<String>,
    pub kisma: f32,
}

struct Masa {
    sayici: Nesne,
    /// Deneme: yalnız bu klasördeki programlar görünür, ana ses gerçekten değişmez.
    deneme: Option<String>,
    deneme_ana: (f32, bool),
    ana: Option<Ana>,
    l: Vec<Oturum>,
    adlar: HashMap<String, String>,
}
impl Masa {
    fn ac() -> Option<Masa> {
        unsafe {
            CoInitializeEx(null(), COINIT_MULTITHREADED as u32);
            let mut p = null_mut();
            let k = CoCreateInstance(&SINIF, null_mut(), CLSCTX_ALL, &I_SAYICI, &mut p);
            Some(Masa {
                sayici: nesne(k, p)?,
                deneme: std::env::var("SESMASASI_DENEME").ok().map(|s| s.to_lowercase()),
                deneme_ana: (0.8, false),
                ana: None,
                l: vec![],
                adlar: HashMap::new(),
            })
        }
    }
    /// Aygıtları ve oturumları baştan okur.
    fn oku(&mut self) {
        unsafe {
            let f: unsafe extern "system" fn(P, i32, i32, *mut P) -> HRESULT = self.sayici.islev(4);
            let mut p = null_mut();
            let d = nesne(f(self.sayici.0, 0, 0, &mut p), p);
            let kimlik = d.as_ref().map(|d| metin(d, 5)).unwrap_or_default();
            if self.ana.as_ref().map(|a| &a.kimlik) != Some(&kimlik) {
                self.ana = d.as_ref().and_then(|d| Some(Ana { kimlik, ses: etkin(d, &I_ANA)?, tepe: etkin(d, &I_TEPE)? }));
            }
            let mut yeni = vec![];
            let f: unsafe extern "system" fn(P, i32, u32, *mut P) -> HRESULT = self.sayici.islev(3);
            let mut p = null_mut();
            let aygitlar = nesne(f(self.sayici.0, 0, 1, &mut p), p);
            for a in aygitlar.iter() {
                for i in 0..ali(a, 3) {
                    let f: unsafe extern "system" fn(P, u32, *mut P) -> HRESULT = a.islev(4);
                    let mut p = null_mut();
                    let Some(d) = nesne(f(a.0, i as u32, &mut p), p) else { continue };
                    let Some(s) = etkin(&d, &I_YONETICI).and_then(|y| al(&y, 5)) else { continue };
                    for j in 0..ali(&s, 3) {
                        let f: unsafe extern "system" fn(P, i32, *mut P) -> HRESULT = s.islev(4);
                        let mut p = null_mut();
                        let Some(o) = nesne(f(s.0, j, &mut p), p).and_then(|o| sor(&o, &I_OTURUM)) else { continue };
                        if ali(&o, 3) == 2 {
                            continue;
                        }
                        yeni.push(o);
                    }
                }
            }
            let mut eski: HashMap<String, Oturum> = self.l.drain(..).map(|o| (o.kimlik.clone(), o)).collect();
            for o in yeni {
                let kimlik = metin(&o, 13);
                if let Some(e) = eski.remove(&kimlik) {
                    self.l.push(e);
                    continue;
                }
                let sistem: unsafe extern "system" fn(P) -> HRESULT = o.islev(15);
                let (anahtar, yol) = if sistem(o.0) == 0 {
                    (SISTEM.to_string(), PathBuf::new())
                } else {
                    let Some((y, ..)) = surec::bak(ali(&o, 14) as u32) else { continue };
                    if y.as_os_str().is_empty() {
                        continue;
                    }
                    (y.to_string_lossy().to_lowercase(), y)
                };
                if self.deneme.as_ref().is_some_and(|d| !anahtar.starts_with(d.as_str())) {
                    continue;
                }
                let anahtar = if self.deneme.is_some() && anahtar.ends_with("\\sistem.exe") { SISTEM.to_string() } else { anahtar };
                let (Some(ses), Some(tepe)) = (sor(&o, &I_SES), sor(&o, &I_TEPE)) else { continue };
                self.l.push(Oturum { kimlik, anahtar, yol, ses, tepe, kontrol: o });
            }
            self.l.retain(|o| ali(&o.kontrol, 3) != 2);
        }
    }
    fn ad(&mut self, o: usize) -> String {
        let o = &self.l[o];
        if let Some(a) = self.adlar.get(&o.anahtar) {
            return a.clone();
        }
        let a = if o.anahtar == SISTEM {
            String::new()
        } else {
            let dosya = || o.yol.file_stem().unwrap_or_default().to_string_lossy().to_string();
            surec::kunye(&o.yol).0.filter(|a| a.chars().count() < 40).unwrap_or_else(dosya)
        };
        self.adlar.insert(o.anahtar.clone(), a.clone());
        a
    }
    fn ana_oku(&self) -> Option<Kanal> {
        let a = self.ana.as_ref()?;
        let (ses, sus) = if self.deneme.is_some() { self.deneme_ana } else { unsafe { (alf(&a.ses, 9), ali(&a.ses, 15) != 0) } };
        let tepe = match self.deneme {
            Some(_) => ses * self.l.iter().filter(|o| !o.sus()).map(|o| unsafe { alf(&o.tepe, 3) } * o.duzey()).fold(0.0, f32::max),
            None => unsafe { alf(&a.tepe, 3) },
        };
        Some(Kanal { anahtar: ANA.into(), ad: String::new(), ses, sus, tepe })
    }
    fn ana_ver(&mut self, ses: Option<f32>, sus: Option<bool>) {
        if self.deneme.is_some() {
            self.deneme_ana = (ses.unwrap_or(self.deneme_ana.0), sus.unwrap_or(self.deneme_ana.1));
            return;
        }
        let Some(a) = &self.ana else { return };
        unsafe {
            if let Some(v) = ses {
                let f: VerF = a.ses.islev(7);
                f(a.ses.0, v.clamp(0.0, 1.0), null());
            }
            if let Some(v) = sus {
                let f: VerI = a.ses.islev(14);
                f(a.ses.0, v as i32, null());
            }
        }
    }
}

/// Kısma sırasında program kapanırsa sesler kısık kalmasın diye asıl düzeyler dosyada durur.
fn sakla(yer: &Path, eski: &HashMap<String, f32>, yeni: &HashMap<String, f32>) {
    let h: HashMap<_, _> = eski.iter().chain(yeni).collect();
    if h.is_empty() {
        let _ = std::fs::remove_file(yer);
    } else if let Ok(s) = corseus_ortak::serde_json::to_vec(&h) {
        let _ = corseus_ortak::depo::guvenli_yaz(yer, &s);
    }
}

pub fn calis(durum: Arc<Mutex<Durum>>, emir: Receiver<Emir>, sahip: isize, ctx: Context, yer: PathBuf) {
    let Some(mut m) = Masa::ac() else {
        durum.lock().unwrap().okundu = true;
        return;
    };
    let mut kural = Kural::default();
    // Kısma yokken geçerli olan düzeyler.
    let mut asil: HashMap<String, f32> = HashMap::new();
    let mut gorulen: std::collections::HashSet<String> = Default::default();
    let mut kurtar: HashMap<String, f32> = std::fs::read(&yer).ok().and_then(|b| corseus_ortak::serde_json::from_slice(&b).ok()).unwrap_or_default();
    let bos = HashMap::new();
    let mut isik: HashMap<String, f32> = HashMap::new();
    let mut carpan = 1.0f32;
    let mut son_oku: Option<Instant> = None;
    let mut konustu: Option<Instant> = None;
    let mut dosyada = !kurtar.is_empty();
    loop {
        let acik = corseus_ortak::win::gorunur(sahip);
        let bekle = if acik { 50 } else if kural.once.is_some() { 80 } else { 900 };
        let mut e = match emir.recv_timeout(Duration::from_millis(bekle)) {
            Ok(e) => Some(e),
            Err(RecvTimeoutError::Timeout) => None,
            Err(_) => Some(Emir::Bitir),
        };
        let mut bitir = false;
        while let Some(x) = e {
            match x {
                Emir::Ses(a, v) if a == ANA => m.ana_ver(Some(v), None),
                Emir::Sus(a, v) if a == ANA => m.ana_ver(None, Some(v)),
                Emir::Ses(a, v) => {
                    asil.insert(a.clone(), v);
                    let c = if kural.once.as_ref() == Some(&a) { 1.0 } else { carpan };
                    m.l.iter().filter(|o| o.anahtar == a).for_each(|o| o.duzey_ver(v * c));
                }
                Emir::Sus(a, v) => m.l.iter().filter(|o| o.anahtar == a).for_each(|o| o.sus_ver(v)),
                Emir::Kur(k) => kural = k,
                Emir::Bitir => bitir = true,
            }
            e = emir.try_recv().ok();
        }
        if bitir {
            if carpan < 1.0 {
                m.l.iter().for_each(|o| if let Some(v) = asil.get(&o.anahtar) { o.duzey_ver(*v) });
            }
            sakla(&yer, &kurtar, &bos);
            return;
        }
        if son_oku.is_none_or(|t| t.elapsed().as_millis() >= 900) {
            son_oku = Some(Instant::now());
            m.oku();
            for o in &m.l {
                if gorulen.insert(o.kimlik.clone()) {
                    if let Some(v) = kurtar.get(&o.anahtar) {
                        o.duzey_ver(*v);
                        asil.insert(o.anahtar.clone(), *v);
                    }
                    if let Some((v, s)) = kural.hafiza.get(&o.anahtar) {
                        o.duzey_ver(*v);
                        o.sus_ver(*s);
                        asil.insert(o.anahtar.clone(), *v);
                    }
                }
            }
            if gorulen.len() > 500 {
                gorulen = m.l.iter().map(|o| o.kimlik.clone()).collect();
            }
            let once = kurtar.len();
            kurtar.retain(|a, _| !m.l.iter().any(|o| o.anahtar == *a));
            // Windows son düzeyi saklar: kısıkken kapanan program açılınca asıl sesine dönsün.
            asil.retain(|a, v| {
                let var = m.l.iter().any(|o| o.anahtar == *a);
                if !var && carpan < 1.0 && kural.once.as_ref() != Some(a) {
                    kurtar.insert(a.clone(), *v);
                }
                var
            });
            if kurtar.len() != once {
                sakla(&yer, &kurtar, if carpan < 1.0 { &asil } else { &bos });
            }
        }
        let tepeler: Vec<f32> = m.l.iter().map(|o| unsafe { alf(&o.tepe, 3) }).collect();
        // Öncelikli program konuşuyorsa ötekiler yumuşakça kısılır.
        if let Some(a) = &kural.once {
            if m.l.iter().zip(&tepeler).any(|(o, t)| o.anahtar == *a && *t > 0.02 && !o.sus()) {
                konustu = Some(Instant::now());
            }
        }
        let hedef = if kural.once.is_some() && konustu.is_some_and(|t| t.elapsed().as_millis() < 1200) { kural.kisma } else { 1.0 };
        let normal = carpan >= 1.0;
        if normal {
            // Başka yerden (Windows'un kendi ayarından) değişen düzey burada da görünsün.
            for o in &m.l {
                asil.insert(o.anahtar.clone(), o.duzey());
            }
        }
        if carpan != hedef {
            if normal {
                sakla(&yer, &kurtar, &asil);
                dosyada = true;
            }
            carpan = if (carpan - hedef).abs() < 0.03 { hedef } else { carpan + (hedef - carpan) * 0.3 };
        }
        if !normal || carpan < 1.0 {
            for o in &m.l {
                let v = *asil.entry(o.anahtar.clone()).or_insert_with(|| o.duzey());
                o.duzey_ver(if kural.once.as_ref() == Some(&o.anahtar) { v } else { v * carpan });
            }
        } else if dosyada {
            sakla(&yer, &kurtar, &bos);
            dosyada = false;
        }
        if !acik {
            continue;
        }
        let mut l: Vec<Kanal> = vec![];
        for i in 0..m.l.len() {
            let (a, t, s) = (m.l[i].anahtar.clone(), tepeler[i] * m.l[i].duzey(), m.l[i].sus());
            if let Some(k) = l.iter_mut().find(|k| k.anahtar == a) {
                k.tepe = k.tepe.max(t);
                k.sus &= s;
                continue;
            }
            let ses = asil.get(&a).copied().unwrap_or(1.0);
            let ad = m.ad(i);
            l.push(Kanal { anahtar: a, ad, ses, sus: s, tepe: t });
        }
        l.sort_by_key(|k| (k.anahtar == SISTEM, k.ad.to_lowercase()));
        let mut ana = m.ana_oku();
        // Işıklar hemen çıkar, yavaş iner; kırkta bir adım yeter, boşuna çizim olmasın.
        for k in l.iter_mut().chain(ana.as_mut()) {
            let e = isik.entry(k.anahtar.clone()).or_default();
            *e = k.tepe.clamp(0.0, 1.0).sqrt().max(*e - 0.05);
            k.tepe = (*e * 40.0).round() / 40.0;
        }        // Simge dosyadan okunur; kilit tutulurken yapılmaz.
        let eksik: Vec<PathBuf> = {
            let d = durum.lock().unwrap();
            m.l.iter().filter(|o| o.anahtar != SISTEM && !d.simgeler.contains_key(&o.anahtar)).map(|o| o.yol.clone()).collect()
        };
        let yeni: Vec<_> = eksik.into_iter().map(|y| (y.to_string_lossy().to_lowercase(), surec::simge(&y, 48).unwrap_or(ColorImage::new([1, 1], corseus_ortak::egui::Color32::TRANSPARENT)))).collect();
        let mut d = durum.lock().unwrap();
        d.simgeler.extend(yeni);
        let fark = |a: &Kanal, b: &Kanal| a.anahtar != b.anahtar || (a.ses - b.ses).abs() > 0.002 || a.sus != b.sus || (a.tepe - b.tepe).abs() > 0.004;
        let degisti = !d.okundu || d.kanallar.len() != l.len() || d.kanallar.iter().zip(&l).any(|(a, b)| fark(a, b)) || match (&d.ana, &ana) {
            (Some(a), Some(b)) => fark(a, b),
            (a, b) => a.is_some() != b.is_some(),
        } || d.kisik != (carpan < 0.97);
        if degisti {
            d.kanallar = l;
            d.ana = ana;
            d.kisik = carpan < 0.97;
            d.okundu = true;
            drop(d);
            ctx.request_repaint();
        }
    }
}
#[cfg(test)]
mod dene {
    use super::*;

    /// Gerçek Windows ses motorunda, yalnız uydurma programlarla (arac\sahte_ses.py) çalışır.
    #[test]
    fn kisilan_ses_geri_doner() {
        if std::env::var("SESMASASI_DENEME").is_err() {
            return;
        }
        let mut m = Masa::ac().unwrap();
        m.oku();
        let bul = |m: &Masa, ad: &str| m.l.iter().position(|o| o.anahtar.contains(ad)).expect("sahte program yok");
        let (kale, sohbet) = (bul(&m, "kale"), bul(&m, "sohbet"));
        let duzey = |m: &Masa| m.l[kale].duzey();
        m.l[kale].duzey_ver(0.9);
        m.l[sohbet].sus_ver(false);
        m.l[sohbet].duzey_ver(1.0);
        let yer = std::env::temp_dir().join("sesmasasi-kisik.json");
        let _ = std::fs::remove_file(&yer);
        let baslat = |once: Option<String>| {
            let (g, a) = std::sync::mpsc::channel();
            let y = yer.clone();
            g.send(Emir::Kur(Kural { once, kisma: 0.3, ..Default::default() })).unwrap();
            (g, std::thread::spawn(move || calis(Default::default(), a, 0, Context::default(), y)))
        };
        let bekle = |k: &dyn Fn() -> bool| (0..120).any(|_| { std::thread::sleep(Duration::from_millis(100)); k() });
        let (g, i) = baslat(Some(m.l[sohbet].anahtar.clone()));
        assert!(bekle(&|| (duzey(&m) - 0.27).abs() < 0.01), "kısılmadı: {}", duzey(&m));
        assert!((m.l[sohbet].duzey() - 1.0).abs() < 0.01);
        assert!(yer.exists());
        let kopya = std::fs::read(&yer).unwrap();
        assert!(bekle(&|| (duzey(&m) - 0.9).abs() < 0.01), "susunca dönmedi: {}", duzey(&m));
        assert!(bekle(&|| (duzey(&m) - 0.27).abs() < 0.01));
        g.send(Emir::Bitir).unwrap();
        i.join().unwrap();
        assert!((duzey(&m) - 0.9).abs() < 0.01, "çıkışta dönmedi: {}", duzey(&m));
        assert!(!yer.exists());
        // Çökme: ses kısık, dosya duruyor.
        m.l[kale].duzey_ver(0.27);
        std::fs::write(&yer, kopya).unwrap();
        let (g, i) = baslat(None);
        assert!(bekle(&|| (duzey(&m) - 0.9).abs() < 0.01), "çökmeden sonra dönmedi: {}", duzey(&m));
        assert!(bekle(&|| !yer.exists()));
        g.send(Emir::Bitir).unwrap();
        i.join().unwrap();
        m.l[kale].duzey_ver(1.0);
    }
}