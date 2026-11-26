//! 64-Direction Trigonometry Lookup Tables and Heading Calculation.
//!
//! Single source of truth for the 64-direction circle (`0..63`, clockwise from Due South)
//! and Q10 fixed-point trigonometry (base 1024).

/// 64-direction cosine table in Q10 fixed-point (base 1024).
pub const DIR64_COS_Q10: [i32; 64] = [
    0, -100, -199, -297, -391, -482, -568, -649, -724, -791, -851, -903, -946, -979, -1004, -1019,
    -1024, -1019, -1004, -979, -946, -903, -851, -791, -724, -649, -568, -482, -391, -297, -199,
    -100, 0, 100, 199, 297, 391, 482, 568, 649, 724, 791, 851, 903, 946, 979, 1004, 1019, 1024,
    1019, 1004, 979, 946, 903, 851, 791, 724, 649, 568, 482, 391, 297, 199, 100,
];

/// 64-direction sine table in Q10 fixed-point (base 1024).
pub const DIR64_SIN_Q10: [i32; 64] = [
    1024, 1019, 1004, 979, 946, 903, 851, 791, 724, 649, 568, 482, 391, 297, 199, 100, 0, -100,
    -199, -297, -391, -482, -568, -649, -724, -791, -851, -903, -946, -979, -1004, -1019, -1024,
    -1019, -1004, -979, -946, -903, -851, -791, -724, -649, -568, -482, -391, -297, -199, -100, 0,
    100, 199, 297, 391, 482, 568, 649, 724, 791, 851, 903, 946, 979, 1004, 1019,
];

/// Returns the Q10 cosine factor for a 64-direction circle index (`0..63`).
#[inline]
pub fn dir64_cos_q10(dir: u8) -> i32 {
    DIR64_COS_Q10[(dir as usize) & 63]
}

/// Returns the Q10 sine factor for a 64-direction circle index (`0..63`).
#[inline]
pub fn dir64_sin_q10(dir: u8) -> i32 {
    DIR64_SIN_Q10[(dir as usize) & 63]
}

/// Computes the 64-direction circle index (`0..63`) from a 2D delta `(dx, dy)`.
///
/// Clockwise from Due South (`0 = South`, `16 = West`, `32 = North`, `48 = East`).
/// In Map Pixel Space (MPS), +X is East, -X is West, +Y is South, -Y is North.
///
/// 1. Computes Euclidean distance `dist = (int)sqrt(dx*dx + dy*dy)`.
/// 2. Computes sine projection `ratio = (dy * 1024) / dist`.
/// 3. Finds nearest table entry in `DIR64_SIN_Q10[0..=32]` (monotonic 1024 -> -1024).
/// 4. If `dx >= 0 && idx != 0`, reflects angle across North-South axis: `64 - idx`.
pub fn dir64_from_delta(dx: i32, dy: i32) -> u8 {
    if dx == 0 && dy == 0 {
        return 0;
    }

    let dist = (((dx as i64) * (dx as i64) + (dy as i64) * (dy as i64)) as f64).sqrt() as i32;
    if dist <= 0 {
        return 0;
    }

    let ratio = (((dy as i64) * 1024) / (dist as i64)) as i32;

    // Search DIR64_SIN_Q10[0..=31] for the largest index where ratio <= sin[i]
    let mut best_i = 0usize;
    for (i, &sin_val) in DIR64_SIN_Q10.iter().enumerate().take(32) {
        if ratio <= sin_val {
            best_i = i;
        } else {
            break;
        }
    }

    // Nearest-neighbor refinement between best_i and best_i + 1
    if best_i < 32 {
        let diff1 = DIR64_SIN_Q10[best_i] - ratio;
        let diff2 = ratio - DIR64_SIN_Q10[best_i + 1];
        if diff1 > diff2 {
            best_i += 1;
        }
    }

    let dir = if dx < 0 || best_i == 0 {
        best_i as u8
    } else {
        (64 - best_i as u8) & 63
    };

    dir & 63
}
