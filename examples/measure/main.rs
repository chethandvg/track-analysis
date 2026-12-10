// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Measures track-analysis against rendered tracks whose tempo, beat grid and key are known
//! exactly: 19 tracks of 90 s from 55 to 175 bpm, in 16 keys, at 44.1 and 48 kHz, made with
//! the released signal-core, synthesis-theory and pitch-math crates (`spec`, `render`).
//!
//! ```text
//! cargo run --release --example measure -- render <dir>   # <dir>/tracks/<rate>/<id>.wav, <dir>/truth.json
//! cargo run --release --example measure -- eval <dir>     # results/native.json and .md, target/measure/
//! cargo run --release --example measure -- sweep          # results/sweep.json and .md
//! ```
//!
//! A WAV's 16-bit samples are read as a browser's decoder gives them (divided by 32768) and
//! analysed through the public API, in chunks of 65 536 frames, as a Web Worker would.
//! `REPEAT` (default 3) sets the timed runs per track; the median is kept. With `MAX_SECONDS`
//! set, `eval` finds the tempo and the key on that much of the start of each track only
//! (`Analyzer::with_max_seconds`) and writes `results/native-max<seconds>.json` and `.md`.
//!
//! Nothing here picks a grid by looking at the answers: a corrected grid is the one the
//! correction comes with (its phase chosen from the audio by `Grid::best_phase`), and it is
//! scored as it is.

mod key;
mod render;
mod score;
mod spec;

use key::{Key, Relation};
use score::{GridScore, TempoClass, TempoScore, median_sorted};
use serde::Serialize;
use spec::{DURATION_S, RATES, Track, Truth, tracks};
use std::fmt::Write as _;
use std::fs;
use std::path::Path;
use std::time::Instant;
use track_analysis::{Analyzer, Correction, Grid, Peaks, TEMPO_RATIOS, Tempo, analyze_tempo};

/// The error type of every fallible step here.
type Error = Box<dyn std::error::Error + Send + Sync>;
/// The result type of every fallible step here.
type Result<T> = std::result::Result<T, Error>;

/// Frames pushed at a time, as `bindings/wasm/worker.mjs` does.
const CHUNK: usize = 65_536;

/// A track rendered at `sr` and written as a 16-bit WAV (the trial's seeds), then read back
/// as a decoder gives it: each 16-bit sample divided by 32768.
fn decoded(track: &Track, index: usize, sr: u32) -> Result<Vec<f32>> {
    let wav = signal_core::write_wav(&render::render(track, sr)?, 1, sr, index as u64 + 1)?;
    from_wav(&wav)
}

/// The samples of a 16-bit WAV as a decoder gives them. signal-core reads 32767 as 1.0, so
/// each value is taken back to its 16-bit number first.
fn from_wav(bytes: &[u8]) -> Result<Vec<f32>> {
    let w = signal_core::read_wav(bytes)?;
    Ok(w.samples
        .iter()
        .map(|&v| (v * 32767.0).round() as f32 / 32768.0)
        .collect())
}

fn render_set(dir: &Path) -> Result<()> {
    let set = tracks();
    for sr in RATES {
        fs::create_dir_all(dir.join(format!("tracks/{sr}")))?;
        for (i, t) in set.iter().enumerate() {
            let x = render::render(t, sr)?;
            fs::write(
                dir.join(t.file(sr)),
                signal_core::write_wav(&x, 1, sr, i as u64 + 1)?,
            )?;
        }
        println!("{} tracks at {sr} Hz", set.len());
    }
    fs::write(
        dir.join("truth.json"),
        serde_json::to_string_pretty(&Truth::new(set))? + "\n",
    )?;
    println!("truth.json written");
    Ok(())
}

/// The beat times of `grid` inside the file.
fn grid_beats(g: &Grid, duration_s: f64) -> Vec<f64> {
    (0..)
        .map(|k| g.beat_time(f64::from(k)))
        .take_while(|&t| t < duration_s)
        .collect()
}

/// The worst error of `g` against the true beats over the file, ms (infinite if ungraded).
fn worst_ms(true_beats: &[f64], g: &Grid) -> f64 {
    score::grid(true_beats, &grid_beats(g, DURATION_S), DURATION_S)
        .map_or(f64::INFINITY, |s| s.max_abs_ms)
}

/// The correction within 4 % of the true tempo, when the tracker's tempo is more than 4 % off.
fn fix(t: &Tempo, truth: f64) -> Option<Correction> {
    let near = |bpm: f64| (bpm / truth - 1.0).abs() <= score::TEMPO_TOLERANCE;
    if near(t.bpm) {
        return None;
    }
    t.alternatives.iter().find(|c| near(c.bpm)).copied()
}

/// The correction's grid through the tracker's first bar start (phase 0), against the true
/// beats: what the person would get with no choice of phase.
fn no_move_ms(t: &Tempo, c: &Correction, true_beats: &[f64]) -> Option<f64> {
    let g = t.grid.scaled(c.num, c.den).ok()?;
    Some(worst_ms(true_beats, &g))
}

/// How often `Grid::best_phase` chose the right phase for one correction.
#[derive(Clone, Copy, Serialize)]
struct PhaseSim {
    num: u32,
    den: u32,
    right: u32,
    cases: u32,
}

/// Misreads simulated from a right grid `g` (the tracker's, at the true tempo): for each
/// ratio `num/den` of `TEMPO_RATIOS` with more than one phase, the grid a tracker that locked
/// onto `den/num` of the tempo would give, through each of `num` neighbouring beats of `g`
/// and with each of its next `den` beats as the bar start. The phase `best_phase` picks on the
/// track's peaks is right when the corrected grid's beats are those of `g` (within 0.05 beat).
fn simulate(g: &Grid, peaks: &Peaks) -> Result<Vec<PhaseSim>> {
    let mut out = Vec::new();
    for &(num, den) in TEMPO_RATIOS.iter().filter(|r| r.1 > 1) {
        let mut sim = PhaseSim {
            num,
            den,
            right: 0,
            cases: 0,
        };
        for s in 0..num {
            let misread = g.scaled_at(den, num, s.into())?;
            for q in 0..den {
                let m = misread.scaled_at(1, 1, q.into())?;
                let c = m.scaled_at(num, den, m.best_phase(num, den, peaks)?.into())?;
                let off = ((c.first_beat() - g.first_beat()) / g.period()).rem_euclid(1.0);
                sim.cases += 1;
                sim.right += u32::from(off.min(1.0 - off) < 0.05);
            }
        }
        out.push(sim);
    }
    Ok(out)
}

#[derive(Serialize)]
struct Row {
    id: String,
    sample_rate: u32,
    true_bpm: f64,
    bpm: Option<f64>,
    tempo: TempoScore,
    /// The correction that gives the true tempo, when the tracker's does not.
    fix: Option<Correction>,
    /// That correction's grid through the tracker's first bar start (phase 0), worst error, ms.
    no_move_ms: Option<f64>,
    /// The grid (the tracker's, or the correction's) against the true beats.
    grid: Option<GridScore>,
    /// The grid's first beat is the true first beat (within 70 ms).
    first_beat_ok: bool,
    /// Every bar start of the grid falls on a true bar start (within 70 ms).
    bars_ok: bool,
    true_key: Option<String>,
    key: Option<String>,
    key_confidence: Option<f64>,
    relation: Option<Relation>,
    fingerprint: String,
    points: usize,
    /// Simulated misreads of this track's grid and the phase chosen for each (tracks whose
    /// own grid is right only).
    phase_sim: Vec<PhaseSim>,
    /// Median ms per minute of audio: pushing the chunks (fingerprint, mono mix, peaks), and
    /// finishing (tempo and key).
    push_ms_per_min: f64,
    finish_ms_per_min: f64,
    /// The analysis itself, for the WebAssembly comparison.
    analysis: track_analysis::Analysis,
}

fn evaluate(dir: &Path) -> Result<()> {
    let truth: Truth = serde_json::from_str(&fs::read_to_string(dir.join("truth.json"))?)?;
    let repeat: usize = std::env::var("REPEAT").map_or(Ok(3), |v| v.parse())?;
    let max_s: Option<f64> = std::env::var("MAX_SECONDS")
        .ok()
        .map(|v| v.parse())
        .transpose()?;
    let peaks_dir = Path::new("target/measure/peaks");
    fs::create_dir_all(peaks_dir)?;
    let mut rows = Vec::new();
    for (ri, &sr) in truth.sample_rates.iter().enumerate() {
        for e in &truth.tracks {
            let t = &e.track;
            let x = from_wav(&fs::read(dir.join(&e.files[ri]))?)?;
            let minutes = x.len() as f64 / f64::from(sr) / 60.0;
            let (mut push, mut finish, mut out) = (vec![], vec![], None);
            for _ in 0..repeat.max(1) {
                let t0 = Instant::now();
                let mut a = Analyzer::new(sr, 1)?;
                if let Some(s) = max_s {
                    a = a.with_max_seconds(s)?;
                }
                a.reserve(x.len());
                for c in x.chunks(CHUNK) {
                    a.push(c)?;
                }
                let t1 = Instant::now();
                let r = a.finish()?;
                push.push((t1 - t0).as_secs_f64() * 1e3 / minutes);
                finish.push(t1.elapsed().as_secs_f64() * 1e3 / minutes);
                out = Some(r);
            }
            let a = out.expect("at least one run");
            push.sort_by(f64::total_cmp);
            finish.sort_by(f64::total_cmp);
            let bytes: Vec<u8> = a
                .peaks
                .values
                .iter()
                .flat_map(|v| v.to_le_bytes())
                .collect();
            fs::write(peaks_dir.join(format!("{}_{sr}.f32", t.id)), bytes)?;

            let bpm = a.tempo.as_ref().map(|t| t.bpm);
            let tempo = score::tempo(t.bpm, bpm);
            let true_beats = t.beats(DURATION_S);
            let fixed = a.tempo.as_ref().and_then(|tp| fix(tp, t.bpm));
            // The grid scored: the tracker's when its tempo is right, else the correction's.
            let grid = match (fixed, &a.tempo) {
                (Some(c), _) => Some(c.grid),
                (None, Some(tp)) if tempo.class == TempoClass::Ok => Some(tp.grid),
                _ => None,
            };
            let no_move = a
                .tempo
                .as_ref()
                .zip(fixed)
                .and_then(|(tp, c)| no_move_ms(tp, &c, &true_beats));
            let true_bars: Vec<f64> = true_beats.iter().step_by(4).copied().collect();
            let score = grid
                .and_then(|g| score::grid(&true_beats, &grid_beats(&g, DURATION_S), DURATION_S));
            let phase_sim = match (&a.tempo, score) {
                (Some(tp), Some(s)) if fixed.is_none() && s.max_abs_ms <= 20.0 => {
                    simulate(&tp.grid, &a.peaks)?
                }
                _ => vec![],
            };
            let first_beat_ok =
                score.is_some_and(|s| s.first_index == 0 && s.first_ms.abs() <= 70.0);
            let bars_ok = grid.is_some_and(|g| {
                let bars: Vec<f64> = grid_beats(&g, DURATION_S)
                    .into_iter()
                    .enumerate()
                    .filter(|&(k, _)| g.is_bar_start(k as i64))
                    .map(|(_, b)| b)
                    .collect();
                score::grid(&true_bars, &bars, DURATION_S).is_some_and(|s| s.max_abs_ms <= 70.0)
            });
            let found = a.key.map(|k| Key::from_parts(i64::from(k.tonic), k.minor));
            rows.push(Row {
                id: t.id.clone(),
                sample_rate: sr,
                true_bpm: t.bpm,
                bpm,
                tempo,
                fix: fixed,
                no_move_ms: no_move,
                grid: score,
                first_beat_ok,
                bars_ok,
                true_key: t.key.map(Key::name),
                key: found.map(Key::name),
                key_confidence: a.key.map(|k| k.confidence),
                relation: t.key.map(|k| Relation::of(k, found)),
                fingerprint: a.fingerprint.clone(),
                points: a.peaks.values.len() / 3,
                phase_sim,
                push_ms_per_min: median_sorted(&push),
                finish_ms_per_min: median_sorted(&finish),
                analysis: track_analysis::Analysis {
                    peaks: track_analysis::Peaks {
                        values: vec![],
                        ..a.peaks.clone()
                    },
                    ..a
                },
            });
            eprintln!("{} at {sr}: {:?} bpm", t.id, bpm);
        }
    }
    fs::create_dir_all("results")?;
    let name = max_s.map_or("native".into(), |s| format!("native-max{s}"));
    fs::write(
        format!("results/{name}.json"),
        serde_json::to_string_pretty(&rows)? + "\n",
    )?;
    let md = table(&rows, max_s);
    fs::write(format!("results/{name}.md"), &md)?;
    println!("{md}");
    Ok(())
}

fn table(rows: &[Row], max_s: Option<f64>) -> String {
    let limit = max_s.map_or(String::new(), |s| {
        format!(" with `MAX_SECONDS={s}`: the tempo and the key from the first {s} s of each track only, the grid scored over the whole 90 s")
    });
    let mut md = format!(
        "# Measured on the rendered test set\n\nWritten by `cargo run --release --example measure -- eval <dir>`{limit}. Columns: true bpm | found | class | the correction that gives the true tempo, and the phase it comes with (chosen from the audio, never from the answers) | grid's worst error over 90 s, ms (the correction's grid; in brackets the same correction through the tracker's bar start, phase 0, when that differs) | first beat right | bar starts right | key | found (confidence) | relation | ms per audio minute: chunks (fingerprint, peaks), finish (tempo, key).\n",
    );
    for sr in RATES {
        let _ = writeln!(md, "\n## {sr} Hz\n");
        for r in rows.iter().filter(|r| r.sample_rate == sr) {
            let no_move = match (r.fix, r.no_move_ms) {
                (Some(c), Some(ms)) if c.phase != 0 => format!(" (phase 0: {ms:.1})"),
                _ => String::new(),
            };
            let _ = writeln!(
                md,
                "- {} | {} | {} | {} | {}{no_move} | {} | {} | {} | {} | {} | {:.0} + {:.0}",
                r.id,
                r.bpm.map_or("-".into(), |b| format!("{b:.3}")),
                r.tempo.class.label(),
                r.fix.map_or("-".into(), |c| format!(
                    "x{}/{} = {:.3}, phase {}",
                    c.num, c.den, c.bpm, c.phase
                )),
                r.grid
                    .map_or("-".into(), |g| format!("{:.1}", g.max_abs_ms)),
                if r.first_beat_ok { "yes" } else { "no" },
                if r.bars_ok { "yes" } else { "no" },
                r.true_key.as_deref().unwrap_or("none"),
                r.key.as_deref().map_or("-".into(), |k| format!(
                    "{k} ({:.2})",
                    r.key_confidence.unwrap_or(f64::NAN)
                )),
                r.relation.map_or("-", Relation::label),
                r.push_ms_per_min,
                r.finish_ms_per_min,
            );
        }
        let set: Vec<&Row> = rows.iter().filter(|r| r.sample_rate == sr).collect();
        let n = set.len();
        let ok = set
            .iter()
            .filter(|r| r.tempo.class == TempoClass::Ok)
            .count();
        let fixes: Vec<&&Row> = set.iter().filter(|r| r.fix.is_some()).collect();
        // A fix within 4 % can still be a wrong tempo (11/16 of it, say): count those whose
        // grid then holds over the whole track, with the phase the correction came with and
        // through the tracker's bar start.
        let held = |ms: Option<f64>| ms.is_some_and(|ms| ms <= 20.0);
        let fixed_grid = fixes
            .iter()
            .filter(|r| held(r.grid.map(|g| g.max_abs_ms)))
            .count();
        let fixed_phase0 = fixes.iter().filter(|r| held(r.no_move_ms)).count();
        let moved = fixes
            .iter()
            .filter(|r| r.fix.is_some_and(|c| c.phase != 0))
            .count();
        let worst = set
            .iter()
            .filter_map(|r| r.grid.map(|g| g.max_abs_ms))
            .fold(0.0_f64, f64::max);
        let within = set
            .iter()
            .filter(|r| held(r.grid.map(|g| g.max_abs_ms)))
            .count();
        let graded = set.iter().filter(|r| r.grid.is_some()).count();
        let first = set.iter().filter(|r| r.first_beat_ok).count();
        let bars = set.iter().filter(|r| r.bars_ok).count();
        let keyed: Vec<&&Row> = set.iter().filter(|r| r.relation.is_some()).collect();
        let count = |rel: Relation| keyed.iter().filter(|r| r.relation == Some(rel)).count();
        let mirex = keyed
            .iter()
            .map(|r| r.relation.map_or(0.0, Relation::weight))
            .sum::<f64>()
            / keyed.len() as f64;
        let mut push: Vec<f64> = set.iter().map(|r| r.push_ms_per_min).collect();
        let mut fin: Vec<f64> = set.iter().map(|r| r.finish_ms_per_min).collect();
        let mut total: Vec<f64> = set
            .iter()
            .map(|r| r.push_ms_per_min + r.finish_ms_per_min)
            .collect();
        for v in [&mut push, &mut fin, &mut total] {
            v.sort_by(f64::total_cmp);
        }
        let simulated: Vec<&Row> = set
            .iter()
            .copied()
            .filter(|r| !r.phase_sim.is_empty())
            .collect();
        let sims: Vec<String> = TEMPO_RATIOS
            .iter()
            .filter(|r| r.1 > 1)
            .map(|&(num, den)| {
                let (right, cases) = simulated
                    .iter()
                    .flat_map(|r| &r.phase_sim)
                    .filter(|p| (p.num, p.den) == (num, den))
                    .fold((0, 0), |(a, b), p| (a + p.right, b + p.cases));
                format!("x{num}/{den} {right} of {cases}")
            })
            .collect();
        let _ = writeln!(
            md,
            "\nSummary at {sr} Hz: tempo right {ok} of {n}; of the {} misses, {} brought within 4 % by one correction, whose grid held within 20 ms over 90 s on {fixed_grid} (through the tracker's bar start, phase 0, it would on {fixed_phase0}; the correction came with another phase on {moved}); grid within 20 ms over 90 s on {within} of {graded} graded tracks (worst {worst:.1} ms); first beat right {first} of {n}; bar starts right {bars} of {n}; key exact {} / fifth {} / relative {} / parallel {} / wrong {} of {} (MIREX weighted {mirex:.2}); ms per audio minute, median (largest): chunks {:.0} ({:.0}), finish {:.0} ({:.0}), total {:.0} ({:.0}).",
            n - ok,
            fixes.len(),
            count(Relation::Exact),
            count(Relation::Fifth),
            count(Relation::Relative),
            count(Relation::Parallel),
            count(Relation::Wrong),
            keyed.len(),
            median_sorted(&push),
            push[n - 1],
            median_sorted(&fin),
            fin[n - 1],
            median_sorted(&total),
            total[n - 1],
        );
        let _ = writeln!(
            md,
            "\nPhase chosen from the audio for simulated misreads of the {} tracks whose own grid held within 20 ms (each grid a tracker would give at the inverse tempo, through each neighbouring beat and with each next beat as the bar start), right: {}.",
            simulated.len(),
            sims.join(", ")
        );
    }
    md
}

#[derive(Serialize)]
struct SweepRow {
    style: &'static str,
    true_bpm: f64,
    sample_rate: u32,
    bpm: Option<f64>,
    tempo: TempoScore,
    fix: Option<Correction>,
    /// The correction's grid against the true beats, worst error over 90 s, ms.
    grid_ms: Option<f64>,
    /// The same correction through the tracker's first bar start (phase 0), ms.
    no_move_ms: Option<f64>,
}

/// The tempo alone at every whole tempo from 90 to 160 bpm and at 105.5, in two styles of the
/// set (four to the floor as t08, backbeat as t14), at both rates.
fn sweep() -> Result<()> {
    const STYLES: [(&str, usize); 2] = [("four (t08, Dm)", 7), ("back (t14, G#m)", 13)];
    let set = tracks();
    let mut tempos: Vec<f64> = (90..=160).map(f64::from).collect();
    tempos.push(105.5);
    tempos.sort_by(f64::total_cmp);
    let jobs: Vec<(&'static str, usize, f64, u32)> = STYLES
        .iter()
        .flat_map(|&(s, src)| {
            tempos
                .iter()
                .flat_map(move |&b| RATES.map(|sr| (s, src, b, sr)))
        })
        .collect();
    let workers = 3;
    let mut done: Vec<(usize, std::result::Result<SweepRow, String>)> = std::thread::scope(|s| {
        let handles: Vec<_> = (0..workers)
            .map(|w| {
                let (jobs, set) = (&jobs, &set);
                s.spawn(move || {
                    jobs.iter()
                        .enumerate()
                        .skip(w)
                        .step_by(workers)
                        .map(|(i, &(style, src, bpm, sr))| {
                            let run = || -> Result<SweepRow> {
                                let mut t = set[src].clone();
                                t.bpm = bpm;
                                let x = decoded(&t, src, sr)?;
                                let found = analyze_tempo(&x, sr)?;
                                let est = found.as_ref().map(|f| f.bpm);
                                let tempo = score::tempo(bpm, est);
                                let fix = found.as_ref().and_then(|f| fix(f, bpm));
                                let beats = t.beats(DURATION_S);
                                Ok(SweepRow {
                                    style,
                                    true_bpm: bpm,
                                    sample_rate: sr,
                                    bpm: est,
                                    tempo,
                                    fix,
                                    grid_ms: fix.map(|c| worst_ms(&beats, &c.grid)),
                                    no_move_ms: found
                                        .as_ref()
                                        .zip(fix)
                                        .and_then(|(f, c)| no_move_ms(f, &c, &beats)),
                                })
                            };
                            (i, run().map_err(|e| e.to_string()))
                        })
                        .collect::<Vec<_>>()
                })
            })
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().expect("a sweep worker panicked"))
            .collect()
    });
    done.sort_by_key(|d| d.0);
    let rows = done
        .into_iter()
        .map(|d| d.1)
        .collect::<std::result::Result<Vec<SweepRow>, String>>()?;
    fs::create_dir_all("results")?;
    fs::write(
        "results/sweep.json",
        serde_json::to_string_pretty(&rows)? + "\n",
    )?;
    let mut md = String::from(
        "# Tempo sweep\n\nWritten by `cargo run --release --example measure -- sweep`: `analyze_tempo` on 90 s renders of two styles of the set at every whole tempo from 90 to 160 bpm and at 105.5 bpm, at both rates. Misses (more than 4 % off), the correction that gives the true tempo, the phase it comes with (chosen from the audio) and its grid's worst error against the true beats over 90 s (in brackets through the tracker's bar start, phase 0, when that differs):\n\n",
    );
    for sr in RATES {
        let all: Vec<&SweepRow> = rows.iter().filter(|r| r.sample_rate == sr).collect();
        let miss: Vec<String> = all
            .iter()
            .filter(|r| r.tempo.class != TempoClass::Ok)
            .map(|r| {
                format!(
                    "{} at {} bpm read as {} ({}), {}",
                    r.style,
                    r.true_bpm,
                    r.bpm.map_or("-".into(), |b| format!("{b:.3}")),
                    r.tempo.class.label(),
                    r.fix.map_or("no alternative within 4 %".into(), |c| {
                        let no_move = match r.no_move_ms {
                            Some(ms) if c.phase != 0 => format!(" (phase 0: {ms:.1} ms)"),
                            _ => String::new(),
                        };
                        format!(
                            "x{}/{} gives {:.3} ({:+.3} bpm), phase {}, grid within {:.1} ms{no_move}",
                            c.num,
                            c.den,
                            c.bpm,
                            c.bpm - r.true_bpm,
                            c.phase,
                            r.grid_ms.unwrap_or(f64::INFINITY)
                        )
                    })
                )
            })
            .collect();
        let _ = writeln!(
            md,
            "- {sr} Hz: {} of {} missed. {}",
            miss.len(),
            all.len(),
            if miss.is_empty() {
                "None.".into()
            } else {
                miss.join("; ") + "."
            }
        );
    }
    fs::write("results/sweep.md", &md)?;
    println!("{md}");
    Ok(())
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    match args.first().map(String::as_str) {
        Some("render") => render_set(Path::new(args.get(1).ok_or("render needs a folder")?)),
        Some("eval") => evaluate(Path::new(args.get(1).ok_or("eval needs a folder")?)),
        Some("sweep") => sweep(),
        _ => Err("usage: measure render <dir> | eval <dir> | sweep".into()),
    }
}
