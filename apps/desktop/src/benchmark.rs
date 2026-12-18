//! Opt-in local playback measurements. Never enqueue filenames, URLs or logs.
use openplayer_playback::{Playback, enhancement::Report};
use std::{
    io::Write,
    sync::mpsc::{SyncSender, sync_channel},
    time::Instant,
};

pub struct Trace {
    writer: SyncSender<String>,
    start: Instant,
    samples: usize,
}
impl Trace {
    pub fn start() -> Option<Self> {
        if std::env::var("OPENPLAYER_BENCHMARK").as_deref() != Ok("1") {
            return None;
        }
        let path = std::env::temp_dir().join(format!(
            "OpenPlayer-{}-{}.csv",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .ok()?
                .as_millis()
        ));
        let mut file = std::fs::File::create_new(path).ok()?;
        let (writer, reader) = sync_channel::<String>(32);
        std::thread::Builder::new()
            .name("playback-trace".into())
            .spawn(move || {
                let header = concat!(
                    "elapsed_ms,event,generation,ticket,position_s,paused,seeking,buffering,",
                    "source_fps,vf_fps,drops,av_ms,renderer_ms,local_usage_mib,",
                    "processor,shaders,display_motion"
                );
                if writeln!(file, "{header}").is_err() {
                    return;
                }
                for line in reader {
                    if writeln!(file, "{line}").is_err() {
                        break;
                    }
                }
            })
            .ok()?;
        Some(Self {
            writer,
            start: Instant::now(),
            samples: 0,
        })
    }
    pub fn mark(&self, event: &str) {
        let _ = self.writer.try_send(format!(
            "{},{event},,,,,,,,,,,,,,,",
            self.start.elapsed().as_millis()
        ));
    }
    pub fn sample(&mut self, p: &Playback, r: &Report) {
        if !p.has_video || self.samples >= 1200 {
            return;
        }
        self.samples += 1;
        let v = &p.details;
        let f = |n: Option<f64>| n.map(|x| format!("{x:.3}")).unwrap_or_default();
        let _ = self.writer.try_send(format!(
            "{},sample,{},{},{:.3},{},{},{},{},{},{},{},{},{},{:?},{:?},{}",
            self.start.elapsed().as_millis(),
            p.generation,
            r.ticket,
            p.position,
            p.paused,
            v.seeking,
            v.buffering,
            f(v.fps),
            f(r.provider.measured_fps),
            r.provider.drops.map(|n| n.to_string()).unwrap_or_default(),
            f(r.provider.av_ms),
            f(r.provider.render_ms),
            r.memory.map(|m| m[1].to_string()).unwrap_or_default(),
            r.processor_state,
            r.shader_state,
            r.display_motion.status
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn trace_columns_align_and_full_queue_drops_instead_of_waiting() {
        let (writer, receiver) = sync_channel(2);
        let mut trace = Trace {
            writer,
            start: Instant::now(),
            samples: 0,
        };
        let video = Playback {
            has_video: true,
            position: 2.5,
            ..Playback::default()
        };
        trace.mark("seek");
        trace.sample(&video, &Report::default());
        trace.mark("effects");
        let lines: Vec<_> = receiver.try_iter().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines.iter().all(|line| line.split(',').count() == 17));
        assert_eq!(lines[1].split(',').nth(4), Some("2.500"));
        trace.samples = 1200;
        trace.sample(&video, &Report::default());
        assert!(receiver.try_recv().is_err());
    }
}
