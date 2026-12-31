//! Sentetik veri üretimi.
//!
//! Yerel bir LLM metni yer tutucularla yazar (`{KİŞİ_1}`, `{TCKN_1}`);
//! değerleri çekirdeğin üreticileri yerleştirir. Değeri biz koyduğumuz için
//! span'lerin yeri ve etiketi kesindir.
//!
//! Akış: [`spec`] belgeyi planlar → [`prompt`] isteği kurar → LLM yazar →
//! [`template`] yer tutucuları ayrıştırır, [`check`] yer tutucuya yapışık
//! metni ve yer tutucu dışında kalmış veriyi arar → [`fill`] ekle uyumlu
//! değerleri yerleştirir → [`hard`] zor durum dönüşümünü uygular → kayıt
//! altın set doğrulayıcısından geçer.
//! [`assemble`] çalıştırmaları birleştirir, tekilleştirir ve böler.
//! [`restore`] bağımsız geri yerleştirme setini üretir (kararlar 0035, 0040).
//! [`label`] etiketleme iş akışıdır (karar 0034).
//!
//! Çalıştırma kılavuzu: `docs/datagen.md`.

pub mod assemble;
pub mod blind;
pub mod check;
pub mod dedup;
pub mod doc;
pub mod error;
pub mod fill;
pub mod handwritten;
pub mod hard;
pub mod inputs;
pub mod job;
pub mod label;
pub mod prompt;
pub mod restore;
pub mod spec;
pub mod stage;
pub mod template;

pub use error::{Error, Result};

/// Üretilen kayıtların yönerge sürümü.
pub const GUIDELINE_VERSION: &str = "0.2.0";
