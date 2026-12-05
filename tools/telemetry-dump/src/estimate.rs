//! Pure geometry estimates derived from the tyre contact frames.
//!
//! AC EVO publishes `tyre_contact_heading` as a world-space unit vector per wheel. The angle
//! between the front-wheel vectors and the average of the rear-wheel vectors is a good proxy for
//! the real wheel angle (the AGA needs `wheels.look`, which the EVO does not expose).
//!
//! The game's axes are assumed to be Y-up, so the horizontal plane is X/Z: the Y component is
//! dropped before measuring the angle, and [`vectors_are_horizontal`] lets the caller print a
//! warning when the data contradicts that assumption.

/// Below this horizontal magnitude a vector carries no usable direction.
const MIN_HORIZONTAL_NORM: f32 = 1e-6;

/// Signed angle in degrees between two horizontal-plane vectors.
///
/// The sign is positive when the first vector is rotated towards `+Z` relative to the reference
/// (in the X/Z plane, `+Y` up). Returns `0.0` when either vector is too short to have a direction,
/// mirroring the `numberGuard` fallback used elsewhere in the project.
///
/// Port of the geometric idea behind AGA `assist.lua`'s real-wheel-angle correction; the EVO
/// equivalent of `wheels.look` is `tyre_contact_heading`.
fn signed_angle_deg(vector: [f32; 3], reference: [f32; 3]) -> f32 {
    let (x, z) = (vector[0], vector[2]);
    let (rx, rz) = (reference[0], reference[2]);
    let norm = (x * x + z * z).sqrt();
    let reference_norm = (rx * rx + rz * rz).sqrt();
    if !(norm.is_finite() && reference_norm.is_finite())
        || norm < MIN_HORIZONTAL_NORM
        || reference_norm < MIN_HORIZONTAL_NORM
    {
        return 0.0;
    }
    // Y component of the 3D cross product of two vectors that lie in the X/Z plane.
    let cross_y = z * rx - x * rz;
    let dot = x * rx + z * rz;
    cross_y.atan2(dot).to_degrees()
}

/// Front-wheel angle relative to the rear axle, in degrees.
///
/// Returns `[FL, FR, average]`. `front` and `rear` hold the `tyre_contact_heading` vectors in the
/// project's wheel order `[FL, FR]` and `[RL, RR]`.
pub fn front_wheel_angle_deg(front: [[f32; 3]; 2], rear: [[f32; 3]; 2]) -> [f32; 3] {
    let reference = [
        (rear[0][0] + rear[1][0]) * 0.5,
        (rear[0][1] + rear[1][1]) * 0.5,
        (rear[0][2] + rear[1][2]) * 0.5,
    ];
    let left = signed_angle_deg(front[0], reference);
    let right = signed_angle_deg(front[1], reference);
    [left, right, (left + right) * 0.5]
}

/// Returns `false` when any vector's vertical component dominates its horizontal component.
///
/// A car on level ground has contact headings (almost) parallel to the X/Z plane, so a `false`
/// result means the Y-up assumption does not hold for this data and the angle estimate above is
/// not trustworthy.
pub fn vectors_are_horizontal(vectors: &[[f32; 3]]) -> bool {
    vectors.iter().all(|vector| {
        let horizontal = (vector[0] * vector[0] + vector[2] * vector[2]).sqrt();
        vector[1].abs() <= horizontal
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Angles are compared with a tolerance, never with `==` (`float_cmp` lint).
    fn assert_deg_close(actual: f32, expected: f32) {
        assert!(
            (actual - expected).abs() < 1e-4,
            "expected {expected} deg, got {actual} deg"
        );
    }

    /// Rotates a vector about the Y axis by `degrees`, the motion used to place a car at an
    /// arbitrary world heading.
    fn rotate_y(vector: [f32; 3], degrees: f32) -> [f32; 3] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [
            vector[0] * cos - vector[2] * sin,
            vector[1],
            vector[0] * sin + vector[2] * cos,
        ]
    }

    /// A wheel pointing towards `+Z` by `degrees` from the `+X` reference.
    fn heading_deg(degrees: f32) -> [f32; 3] {
        let (sin, cos) = degrees.to_radians().sin_cos();
        [cos, 0.0, sin]
    }

    #[test]
    fn straight_wheels_report_zero() {
        let straight = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let angles = front_wheel_angle_deg(straight, straight);
        assert_deg_close(angles[0], 0.0);
        assert_deg_close(angles[1], 0.0);
        assert_deg_close(angles[2], 0.0);
    }

    #[test]
    fn positive_ten_degrees() {
        let rear = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let front = [heading_deg(10.0), heading_deg(10.0)];
        let angles = front_wheel_angle_deg(front, rear);
        assert_deg_close(angles[0], 10.0);
        assert_deg_close(angles[1], 10.0);
        assert_deg_close(angles[2], 10.0);
    }

    #[test]
    fn negative_ten_degrees() {
        let rear = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let front = [heading_deg(-10.0), heading_deg(-10.0)];
        let angles = front_wheel_angle_deg(front, rear);
        assert_deg_close(angles[0], -10.0);
        assert_deg_close(angles[1], -10.0);
        assert_deg_close(angles[2], -10.0);
    }

    #[test]
    fn arbitrary_car_heading_preserves_the_angle() {
        // Rotating the whole reference frame must not change a relative angle.
        let heading = 37.0;
        let rear = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]].map(|vector| rotate_y(vector, heading));
        let front = [heading_deg(10.0), heading_deg(10.0)].map(|vector| rotate_y(vector, heading));
        let angles = front_wheel_angle_deg(front, rear);
        assert_deg_close(angles[0], 10.0);
        assert_deg_close(angles[1], 10.0);
        assert_deg_close(angles[2], 10.0);
    }

    #[test]
    fn wheels_can_differ() {
        let rear = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let front = [heading_deg(10.0), heading_deg(-4.0)];
        let angles = front_wheel_angle_deg(front, rear);
        assert_deg_close(angles[0], 10.0);
        assert_deg_close(angles[1], -4.0);
        assert_deg_close(angles[2], 3.0);
    }

    #[test]
    fn zero_vectors_fall_back_to_zero() {
        let rear = [[0.0; 3], [0.0; 3]];
        let front = [heading_deg(10.0), [0.0; 3]];
        let angles = front_wheel_angle_deg(front, rear);
        assert_deg_close(angles[0], 0.0);
        assert_deg_close(angles[1], 0.0);
        assert_deg_close(angles[2], 0.0);
    }

    #[test]
    fn non_finite_vectors_fall_back_to_zero() {
        let rear = [[1.0, 0.0, 0.0], [1.0, 0.0, 0.0]];
        let front = [[f32::NAN, 0.0, 1.0], [f32::INFINITY, 0.0, 1.0]];
        let angles = front_wheel_angle_deg(front, rear);
        assert_deg_close(angles[0], 0.0);
        assert_deg_close(angles[1], 0.0);
    }

    #[test]
    fn horizontal_detection_matches_the_y_up_assumption() {
        assert!(vectors_are_horizontal(&[[1.0, 0.0, 0.0], [0.0, 0.01, 1.0]]));
        assert!(!vectors_are_horizontal(&[[0.1, 1.0, 0.0], [1.0, 0.0, 0.0]]));
    }
}
