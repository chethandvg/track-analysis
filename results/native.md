# Measured on the rendered test set

Written by `cargo run --release --example measure -- eval <dir>`. Columns: true bpm | found | class | the correction that gives the true tempo, and the phase it comes with (chosen from the audio, never from the answers) | grid's worst error over 90 s, ms (the correction's grid; in brackets the same correction through the tracker's bar start, phase 0, when that differs) | first beat right | bar starts right | key | found (confidence) | relation | ms per audio minute: chunks (fingerprint, peaks), finish (tempo, key).

## 44100 Hz

- t01_slow_55_Eb | 110.000 | double | x1/2 = 55.000, phase 0 | 9.0 | yes | yes | Eb | Eb (0.78) | exact | 33 + 683
- t02_slow_58_F#m | 58.000 | ok | - | 14.7 | yes | yes | F#m | F#m (0.75) | exact | 33 + 679
- t03_hiphop_70_Bm | 140.000 | double | x1/2 = 70.000, phase 0 | 5.3 | yes | yes | Bm | Bm (0.77) | exact | 33 + 695
- t04_harmony_80_E | 160.000 | double | x1/2 = 80.000, phase 0 | 1.4 | yes | yes | E | E (0.78) | exact | 34 + 685
- t05_boombap_88_Cm | 88.000 | ok | - | 0.1 | yes | yes | Cm | Cm (0.76) | exact | 33 + 681
- t06_swing_96_G | 96.000 | ok | - | 1.9 | yes | yes | G | G (0.79) | exact | 33 + 402
- t07_drums_100 | 100.000 | ok | - | 1.1 | yes | yes | none | F#m (0.09) | - | 36 + 674
- t08_frac_105.5_Dm | 105.501 | ok | - | 1.3 | yes | yes | Dm | Dm (0.73) | exact | 33 + 693
- t09_intro_120_Bb | 120.000 | ok | - | 8.6 | yes | no | Bb | Bb (0.77) | exact | 33 + 666
- t10_house_124_Am | 124.000 | ok | - | 0.9 | yes | yes | Am | Am (0.74) | exact | 33 + 389
- t11_silence_128_C | 128.000 | ok | - | 1.6 | yes | yes | C | C (0.79) | exact | 34 + 385
- t12_techno_132_Gm | 132.000 | ok | - | 1.0 | yes | yes | Gm | Gm (0.72) | exact | 34 + 407
- t13_trance_140_F# | 140.000 | ok | - | 1.9 | yes | yes | F# | F# (0.79) | exact | 33 + 699
- t14_back_150_G#m | 150.000 | ok | - | 0.4 | yes | yes | G#m | G#m (0.76) | exact | 33 + 394
- t15_fast_165_B | 165.000 | ok | - | 1.2 | yes | yes | B | B (0.79) | exact | 33 + 408
- t16_dnb_174_Fm | 174.000 | ok | - | 0.6 | yes | yes | Fm | Fm (0.68) | exact | 34 + 691
- t17_top_175_Db | 174.997 | ok | - | 7.8 | yes | yes | Db | Db (0.74) | exact | 33 + 678
- t18_brightbass_105.5_Dm | 105.501 | ok | - | 1.3 | yes | yes | Dm | D (0.51) | parallel | 33 + 662
- t19_brightbass_174_Fm | 174.000 | ok | - | 0.3 | yes | yes | Fm | F (0.70) | parallel | 33 + 671

Summary at 44100 Hz: tempo right 16 of 19; of the 3 misses, 3 brought within 4 % by one correction, whose grid held within 20 ms over 90 s on 3 (through the tracker's bar start, phase 0, it would on 3; the correction came with another phase on 0); grid within 20 ms over 90 s on 19 of 19 graded tracks (worst 14.7 ms); first beat right 19 of 19; bar starts right 18 of 19; key exact 16 / fifth 0 / relative 0 / parallel 2 / wrong 0 of 18 (MIREX weighted 0.91); ms per audio minute, median (largest): chunks 33 (36), finish 674 (699), total 710 (732).

Phase chosen from the audio for simulated misreads of the 16 tracks whose own grid held within 20 ms (each grid a tracker would give at the inverse tempo, through each neighbouring beat and with each next beat as the bar start), right: x1/2 32 of 32, x2/3 96 of 96, x3/2 96 of 96, x3/4 192 of 192, x4/3 192 of 192.

## 48000 Hz

- t01_slow_55_Eb | 110.000 | double | x1/2 = 55.000, phase 0 | 1.3 | yes | yes | Eb | Eb (0.78) | exact | 36 + 681
- t02_slow_58_F#m | 58.000 | ok | - | 19.0 | yes | yes | F#m | F#m (0.74) | exact | 36 + 679
- t03_hiphop_70_Bm | 140.000 | double | x1/2 = 70.000, phase 0 | 2.0 | yes | yes | Bm | Bm (0.75) | exact | 36 + 687
- t04_harmony_80_E | 160.000 | double | x1/2 = 80.000, phase 0 | 4.5 | yes | yes | E | E (0.78) | exact | 36 + 405
- t05_boombap_88_Cm | 88.000 | ok | - | 3.0 | yes | yes | Cm | Cm (0.75) | exact | 36 + 682
- t06_swing_96_G | 96.000 | ok | - | 2.7 | yes | yes | G | G (0.78) | exact | 35 + 690
- t07_drums_100 | 100.000 | ok | - | 3.0 | yes | yes | none | G#m (0.25) | - | 39 + 691
- t08_frac_105.5_Dm | 70.327 | x2/3 or x3/2 | x3/2 = 105.490, phase 1 | 11.4 (phase 0: 281.4) | yes | no | Dm | Dm (0.71) | exact | 36 + 710
- t09_intro_120_Bb | 120.000 | ok | - | 8.7 | yes | no | Bb | Bb (0.79) | exact | 37 + 755
- t10_house_124_Am | 124.000 | ok | - | 5.2 | yes | yes | Am | Am (0.72) | exact | 38 + 429
- t11_silence_128_C | 128.000 | ok | - | 5.3 | yes | yes | C | C (0.79) | exact | 36 + 413
- t12_techno_132_Gm | 132.000 | ok | - | 4.6 | yes | yes | Gm | Gm (0.73) | exact | 36 + 435
- t13_trance_140_F# | 140.000 | ok | - | 5.3 | yes | yes | F# | F# (0.79) | exact | 38 + 743
- t14_back_150_G#m | 150.000 | ok | - | 2.3 | yes | yes | G#m | G#m (0.77) | exact | 36 + 423
- t15_fast_165_B | 165.000 | ok | - | 2.5 | yes | yes | B | B (0.80) | exact | 36 + 429
- t16_dnb_174_Fm | 174.000 | ok | - | 0.7 | yes | yes | Fm | Fm (0.70) | exact | 36 + 725
- t17_top_175_Db | 174.999 | ok | - | 4.6 | yes | yes | Db | Db (0.75) | exact | 37 + 762
- t18_brightbass_105.5_Dm | 72.527 | x2/3 or x3/2 | x3/2 = 108.790, phase 1 | 284.0 (phase 0: 284.2) | no | no | Dm | Dm (0.77) | exact | 36 + 715
- t19_brightbass_174_Fm | 174.000 | ok | - | 1.3 | yes | yes | Fm | Fm (0.74) | exact | 36 + 714

Summary at 48000 Hz: tempo right 14 of 19; of the 5 misses, 5 brought within 4 % by one correction, whose grid held within 20 ms over 90 s on 4 (through the tracker's bar start, phase 0, it would on 3; the correction came with another phase on 2); grid within 20 ms over 90 s on 18 of 19 graded tracks (worst 284.0 ms); first beat right 18 of 19; bar starts right 16 of 19; key exact 18 / fifth 0 / relative 0 / parallel 0 / wrong 0 of 18 (MIREX weighted 1.00); ms per audio minute, median (largest): chunks 36 (39), finish 687 (762), total 724 (799).

Phase chosen from the audio for simulated misreads of the 14 tracks whose own grid held within 20 ms (each grid a tracker would give at the inverse tempo, through each neighbouring beat and with each next beat as the bar start), right: x1/2 28 of 28, x2/3 84 of 84, x3/2 84 of 84, x3/4 168 of 168, x4/3 168 of 168.
