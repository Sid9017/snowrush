//! Persistent progress saved atomically to `GIZLET_SAVE_DIR/progress.txt`.

use crate::penguin::RideStyle;
use std::path::PathBuf;

const FILE: &str = "progress.txt";

#[cfg(target_os = "emscripten")]
unsafe extern "C" {
    fn sr_restore_save();
    fn sr_flush_save() -> i32;
}

#[derive(Default)]
pub struct Save {
    dir: PathBuf,
    pub best_distance: i32,
    pub best_score: i32,
    pub best_speed: i32,
    pub total_herrings: u32,
    pub runs: u32,
    pub style: usize,
    pub lang: String,
    pub seed: u64,
}

impl Save {
    pub fn load() -> Self {
        #[cfg(target_os = "emscripten")]
        unsafe {
            sr_restore_save();
        }
        let explicit = std::env::var_os("GIZLET_SAVE_DIR");
        let dir = if cfg!(target_os = "emscripten") {
            PathBuf::from("/save")
        } else {
            explicit
                .map(PathBuf::from)
                .or_else(|| {
                    if cfg!(target_os = "macos") {
                        std::env::var_os("HOME")
                            .map(|h| PathBuf::from(h).join("Library/Application Support/io.gizlet.snowrush"))
                    } else if cfg!(windows) {
                        std::env::var_os("LOCALAPPDATA").map(|b| PathBuf::from(b).join("SnowRush/saves"))
                    } else {
                        None
                    }
                })
                .unwrap_or_else(|| PathBuf::from("save"))
        };

        let mut s = Self {
            dir,
            seed: 2026,
            ..Self::default()
        };
        if let Ok(text) = std::fs::read_to_string(s.dir.join(FILE)) {
            s.parse(&text);
        }
        s
    }

    pub fn ride_style(&self) -> RideStyle {
        RideStyle::from_index(self.style)
    }

    pub fn set_ride_style(&mut self, style: RideStyle) {
        self.style = style.index();
    }

    fn parse(&mut self, text: &str) {
        for line in text.lines() {
            let parts: Vec<&str> = line.split_whitespace().collect();
            match parts.as_slice() {
                ["best_distance", n] => self.best_distance = n.parse().unwrap_or(0),
                ["best_score", n] => self.best_score = n.parse().unwrap_or(0),
                ["best_speed", n] => self.best_speed = n.parse().unwrap_or(0),
                ["total_herrings", n] => self.total_herrings = n.parse().unwrap_or(0),
                ["runs", n] => self.runs = n.parse().unwrap_or(0),
                ["style", n] => self.style = n.parse::<usize>().unwrap_or(0).min(1),
                ["seed", n] => self.seed = n.parse().unwrap_or(2026),
                ["lang", l] => self.lang = (*l).to_string(),
                _ => {}
            }
        }
    }

    fn render(&self) -> String {
        let mut out = format!(
            "best_distance {}\nbest_score {}\nbest_speed {}\ntotal_herrings {}\nruns {}\nstyle {}\nseed {}\n",
            self.best_distance, self.best_score, self.best_speed, self.total_herrings, self.runs, self.style, self.seed
        );
        if !self.lang.is_empty() {
            out.push_str(&format!("lang {}\n", self.lang));
        }
        out
    }

    pub fn store(&self) {
        let tmp = self.dir.join(format!("{FILE}.tmp"));
        if std::fs::create_dir_all(&self.dir).is_ok() && std::fs::write(&tmp, self.render()).is_ok() {
            let _ = std::fs::rename(&tmp, self.dir.join(FILE));
            #[cfg(target_os = "emscripten")]
            unsafe {
                let _ = sr_flush_save();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn save_round_trips() {
        let mut s = Save {
            best_distance: 1840,
            best_score: 12450,
            best_speed: 158,
            total_herrings: 42,
            runs: 7,
            style: 1,
            lang: "zh".into(),
            seed: 7777,
            ..Save::default()
        };
        let rendered = s.render();
        s = Save::default();
        s.parse(&rendered);
        assert_eq!(s.best_distance, 1840);
        assert_eq!(s.best_score, 12450);
        assert_eq!(s.ride_style(), RideStyle::Snowboard);
        assert_eq!(s.lang, "zh");
        assert_eq!(s.seed, 7777);
    }
}
