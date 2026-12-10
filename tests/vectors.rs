// SPDX-License-Identifier: Apache-2.0
// SPDX-FileCopyrightText: 2026 Chethan Dandebala Venkatarama

//! Golden-vector tests. The Python and WebAssembly bindings check the same
//! `vectors/*.json` cases, so all three implementations give the same answers.

use golden_vectors::{Outcome, f64_arg};
use serde_json::{Value, json};
use std::error::Error;
use track_analysis as ta;

type Res = Result<Value, Box<dyn Error>>;

/// Argument `i` as a whole number of type `T`; a fraction or an out-of-range value (a
/// negative channel count, say) is rejected, as the Python and JavaScript bindings reject it.
fn int<T: TryFrom<i64>>(args: &[Value], i: usize) -> Result<T, Box<dyn Error>>
where
    T::Error: Error + 'static,
{
    let v = args[i]
        .as_i64()
        .ok_or_else(|| format!("argument {i} must be a whole number, got {}", args[i]))?;
    Ok(T::try_from(v)?)
}

/// Argument `i`, an array of numbers, as `f64`.
fn floats(args: &[Value], i: usize) -> Vec<f64> {
    let items = args[i].as_array().expect("an array of numbers");
    items
        .iter()
        .map(|v| v.as_f64().expect("a number"))
        .collect()
}

/// Argument `i` as samples: each number rounded to the nearest `f32`, as the bindings take it.
fn samples(args: &[Value], i: usize) -> Vec<f32> {
    floats(args, i).into_iter().map(|v| v as f32).collect()
}

/// The grid given by arguments 0, 1 and 2.
fn grid(a: &[Value]) -> Result<ta::Grid, Box<dyn Error>> {
    Ok(ta::Grid::new(f64_arg(a, 0), f64_arg(a, 1), int(a, 2)?)?)
}

/// Runs the crate's function `name`; `None` if there is no such function.
fn call(name: &str, a: &[Value]) -> Option<Res> {
    let x = |i| f64_arg(a, i);
    let run = |f: &dyn Fn() -> Res| Some(f());
    match name {
        "mono_mix" => run(&|| Ok(json!(ta::mono_mix(&samples(a, 0), int(a, 1)?)?))),
        "band_peaks" => run(&|| {
            let p = ta::band_peaks(&samples(a, 0), int(a, 1)?, int(a, 2)?, x(3))?;
            Ok(serde_json::to_value(p)?)
        }),
        "fingerprint" => run(&|| {
            Ok(json!(ta::fingerprint(
                &samples(a, 0),
                int(a, 1)?,
                int(a, 2)?
            )?))
        }),
        "tempo_alternatives" => run(&|| Ok(serde_json::to_value(ta::tempo_alternatives(x(0))?)?)),
        "grid_new" => run(&|| Ok(serde_json::to_value(grid(a)?)?)),
        "grid_shift" => run(&|| Ok(serde_json::to_value(grid(a)?.shifted(x(3))?)?)),
        "grid_scale" => run(&|| {
            // The beat to go through is optional, as in the bindings (0, the bar start).
            let beat = if a.len() > 5 { int(a, 5)? } else { 0 };
            Ok(serde_json::to_value(grid(a)?.scaled_at(
                int(a, 3)?,
                int(a, 4)?,
                beat,
            )?)?)
        }),
        "grid_bar_start_at" => {
            run(&|| Ok(serde_json::to_value(grid(a)?.with_bar_start_at(x(3))?)?))
        }
        "grid_from_taps" => run(&|| Ok(serde_json::to_value(ta::Grid::from_taps(&floats(a, 0))?)?)),
        "key_name" => run(&|| {
            let minor = a[1].as_bool().ok_or("argument 1 must be true or false")?;
            Ok(json!(ta::key_name(int(a, 0)?, minor)?))
        }),
        _ => None,
    }
}

/// Maps each vector's `fn` name to this crate's implementation.
fn dispatch(name: &str, args: &[Value]) -> Outcome {
    call(name, args).map_or_else(|| Outcome::unknown(name, args), Outcome::from)
}

#[test]
fn golden_vectors() {
    golden_vectors::check_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/vectors"), dispatch);
}
