//! Bezier path primitives and digitized-point curve fitting.
//!
//! The fitting routines follow the Schneider algorithm used by JSesh's
//! JHotDraw `Bezier` helper, with Rust-owned point and path types.

use serde::{Deserialize, Serialize};

pub const C0_MASK: u8 = 0;
pub const C1_MASK: u8 = 1;
pub const C2_MASK: u8 = 2;
pub const C1C2_MASK: u8 = C1_MASK | C2_MASK;

#[derive(Debug, Clone, Copy, Default, PartialEq, Serialize, Deserialize)]
pub struct Point2 {
    pub x: f64,
    pub y: f64,
}

impl Point2 {
    pub const fn new(x: f64, y: f64) -> Self {
        Self { x, y }
    }

    fn distance_squared(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        dx * dx + dy * dy
    }

    fn distance(self, other: Self) -> f64 {
        self.distance_squared(other).sqrt()
    }

    fn scale(self, factor: f64) -> Self {
        Self::new(self.x * factor, self.y * factor)
    }

    fn normalized(self) -> Self {
        let length = self.distance(Point2::default());
        if length == 0.0 {
            self
        } else {
            self.scale(1.0 / length)
        }
    }

    fn dot(self, other: Self) -> f64 {
        self.x * other.x + self.y * other.y
    }
}

impl std::ops::Add for Point2 {
    type Output = Self;

    fn add(self, other: Self) -> Self::Output {
        Self::new(self.x + other.x, self.y + other.y)
    }
}

impl std::ops::Sub for Point2 {
    type Output = Self;

    fn sub(self, other: Self) -> Self::Output {
        Self::new(self.x - other.x, self.y - other.y)
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct BezierNode {
    pub mask: u8,
    pub control_points: [Point2; 3],
    pub keep_colinear: bool,
}

impl BezierNode {
    pub fn new(point: Point2) -> Self {
        Self {
            mask: C0_MASK,
            control_points: [point; 3],
            keep_colinear: true,
        }
    }

    pub fn point(&self) -> Point2 {
        self.control_points[0]
    }
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct BezierPath {
    pub nodes: Vec<BezierNode>,
    pub is_closed: bool,
}

impl BezierPath {
    pub fn is_empty(&self) -> bool {
        self.nodes.is_empty()
    }

    pub fn add(&mut self, point: Point2) {
        self.nodes.push(BezierNode::new(point));
    }

    pub fn move_to(&mut self, point: Point2) -> Result<(), BezierError> {
        if !self.nodes.is_empty() {
            return Err(BezierError::InvalidPathState);
        }
        let mut node = BezierNode::new(point);
        node.keep_colinear = false;
        self.nodes.push(node);
        Ok(())
    }

    pub fn line_to(&mut self, point: Point2) -> Result<(), BezierError> {
        let Some(last) = self.nodes.last_mut() else {
            return Err(BezierError::InvalidPathState);
        };
        last.keep_colinear = false;
        self.add(point);
        Ok(())
    }

    pub fn curve_to(
        &mut self,
        control1: Point2,
        control2: Point2,
        end: Point2,
    ) -> Result<(), BezierError> {
        let Some(last) = self.nodes.last_mut() else {
            return Err(BezierError::InvalidPathState);
        };
        last.mask |= C2_MASK;
        last.control_points[2] = control1;
        if last.mask & C1C2_MASK == C1C2_MASK {
            let incoming_angle = (last.control_points[1].y - last.control_points[0].y)
                .atan2(last.control_points[1].x - last.control_points[0].x);
            let outgoing_angle = (last.control_points[0].y - last.control_points[2].y)
                .atan2(last.control_points[0].x - last.control_points[2].x);
            last.keep_colinear = (incoming_angle - outgoing_angle).abs() < 0.001;
        }
        let mut node = BezierNode::new(end);
        node.mask = C1_MASK;
        node.control_points[1] = control2;
        self.nodes.push(node);
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BezierError {
    InvalidTolerance,
    NonFinitePoint,
    InvalidPathState,
}

impl std::fmt::Display for BezierError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::InvalidTolerance => {
                write!(f, "Bezier fitting tolerance must be finite and positive")
            }
            Self::NonFinitePoint => write!(f, "Bezier fitting points must have finite coordinates"),
            Self::InvalidPathState => {
                write!(f, "Bezier path operation is invalid in the current state")
            }
        }
    }
}

impl std::error::Error for BezierError {}

/// Fit cubic Bezier segments to a sampled stroke.
pub fn fit_bezier_path(points: &[Point2], error: f64) -> Result<BezierPath, BezierError> {
    if !error.is_finite() || error <= 0.0 {
        return Err(BezierError::InvalidTolerance);
    }
    if points
        .iter()
        .any(|point| !point.x.is_finite() || !point.y.is_finite())
    {
        return Err(BezierError::NonFinitePoint);
    }

    let segments = split_at_corners(points, 77.0 / 180.0 * std::f64::consts::PI, error * error);
    let segments: Vec<_> = segments
        .iter()
        .map(|segment| reduce_noise(&remove_close_points(segment, error * 2.0), 0.8))
        .collect();
    let mut path = BezierPath::default();

    for segment in segments {
        match segment.len() {
            0 => {}
            1 => path.add(segment[0]),
            2 => {
                if path.is_empty() {
                    path.add(segment[0]);
                }
                path.line_to(segment[1])?;
            }
            _ => {
                if path.is_empty() {
                    path.add(segment[0]);
                }
                let tangent_start = left_tangent(&segment, 0);
                let tangent_end = right_tangent(&segment, segment.len() - 1);
                fit_cubic(
                    &segment,
                    0,
                    segment.len() - 1,
                    tangent_start,
                    tangent_end,
                    error * error,
                    &mut path,
                )?;
            }
        }
    }

    Ok(path)
}

/// Remove consecutive samples whose distance is less than `min_distance`.
pub fn remove_close_points(points: &[Point2], min_distance: f64) -> Vec<Point2> {
    if min_distance <= 0.0 {
        return remove_coincident_points(points);
    }
    let Some(&first) = points.first() else {
        return Vec::new();
    };

    let threshold = min_distance * min_distance;
    let mut result = vec![first];
    let mut previous = first;
    for &point in points {
        if previous.distance_squared(point) > threshold {
            result.push(point);
            previous = point;
        }
    }
    if previous != *points.last().expect("non-empty points") {
        *result.last_mut().expect("first point was added") =
            *points.last().expect("non-empty points");
    }
    result
}

/// Split a sampled stroke at sharp changes of direction.
pub fn split_at_corners(points: &[Point2], max_angle: f64, min_distance: f64) -> Vec<Vec<Point2>> {
    let corners = find_corners(points, max_angle, min_distance);
    if corners.is_empty() {
        return vec![points.to_vec()];
    }

    let mut segments = Vec::with_capacity(corners.len() + 1);
    segments.push(points[..=corners[0]].to_vec());
    for pair in corners.windows(2) {
        segments.push(points[pair[0]..=pair[1]].to_vec());
    }
    segments.push(points[*corners.last().expect("corners is non-empty")..].to_vec());
    segments
}

/// Find the sample indices whose change of direction is at least `min_angle`.
pub fn find_corners(points: &[Point2], min_angle: f64, min_distance: f64) -> Vec<usize> {
    let mut corners = Vec::new();
    let squared_distance = min_distance * min_distance;
    let mut previous_corner: Option<usize> = None;
    if points.len() < 3 {
        return corners;
    }

    for index in 1..points.len() - 1 {
        let point = points[index];
        let mut previous = None;
        let mut intersects_previous_corner = false;
        for candidate in (0..index).rev() {
            if Some(candidate) == previous_corner
                || points[candidate].distance_squared(point) >= squared_distance
            {
                previous = Some(points[candidate]);
                intersects_previous_corner =
                    previous_corner.is_some_and(|corner| candidate < corner);
                break;
            }
        }
        let Some(previous) = previous else {
            continue;
        };

        let next = ((index + 1)..points.len())
            .find(|&candidate| points[candidate].distance_squared(point) >= squared_distance)
            .map(|candidate| points[candidate]);
        let Some(next) = next else {
            continue;
        };

        let angle_previous = (previous.y - point.y).atan2(previous.x - point.x);
        let angle_next = (next.y - point.y).atan2(next.x - point.x);
        let angle = (angle_previous - angle_next).abs();
        if angle < std::f64::consts::PI - min_angle || angle > std::f64::consts::PI + min_angle {
            if intersects_previous_corner {
                if let Some(last) = corners.last_mut() {
                    *last = index;
                }
            } else {
                corners.push(index);
            }
            previous_corner = Some(index);
        }
    }
    corners
}

/// Smooth interior samples using the weighted three-point noise filter.
pub fn reduce_noise(points: &[Point2], weight: f64) -> Vec<Point2> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let mut result = vec![first];
    let neighbour_weight = (1.0 - weight) / 2.0;
    for index in 1..points.len().saturating_sub(1) {
        let current = points[index];
        let previous = points[index - 1];
        let next = points[index + 1];
        result.push(Point2::new(
            current.x * weight + neighbour_weight * (previous.x + next.x),
            current.y * weight + neighbour_weight * (previous.y + next.y),
        ));
    }
    if points.len() > 1 {
        result.push(*points.last().expect("non-empty points"));
    }
    result
}

fn remove_coincident_points(points: &[Point2]) -> Vec<Point2> {
    let Some(&first) = points.first() else {
        return Vec::new();
    };
    let mut result = vec![first];
    let mut previous = first;
    for &point in points {
        if point != previous {
            result.push(point);
            previous = point;
        }
    }
    result
}

fn fit_cubic(
    points: &[Point2],
    first: usize,
    last: usize,
    tangent_start: Point2,
    tangent_end: Point2,
    error_squared: f64,
    path: &mut BezierPath,
) -> Result<(), BezierError> {
    let point_count = last - first + 1;
    if point_count == 2 {
        let distance = points[last].distance(points[first]) / 3.0;
        let control1 = points[first] + tangent_start.scale(distance);
        let control2 = points[last] + tangent_end.scale(distance);
        path.curve_to(control1, control2, points[last])?;
        return Ok(());
    }

    let mut tangent_start = tangent_start;
    let mut parameters = chord_length_parameterize(points, first, last);
    let mut curve = generate_bezier(points, first, last, &parameters, tangent_start, tangent_end);
    let (mut max_error, mut split_point) =
        compute_max_error(points, first, last, &curve, &parameters);
    if max_error < error_squared {
        add_curve_to(
            &curve,
            path,
            error_squared,
            first == 0 && last == points.len() - 1,
        )?;
        return Ok(());
    }

    let iteration_error = error_squared * error_squared;
    if max_error < iteration_error {
        for _ in 0..4 {
            let improved = reparameterize(points, first, last, &parameters, &curve);
            curve = generate_bezier(points, first, last, &improved, tangent_start, tangent_end);
            (max_error, split_point) = compute_max_error(points, first, last, &curve, &improved);
            if max_error < error_squared {
                add_curve_to(
                    &curve,
                    path,
                    error_squared,
                    first == 0 && last == points.len() - 1,
                )?;
                return Ok(());
            }
            parameters = improved;
        }
    }

    split_point = split_point.clamp(first + 1, last - 1);
    let tangent_center = center_tangent(points, split_point);
    fit_cubic(
        points,
        first,
        split_point,
        tangent_start,
        tangent_center,
        error_squared,
        path,
    )?;
    tangent_start = tangent_center.scale(-1.0);
    fit_cubic(
        points,
        split_point,
        last,
        tangent_start,
        tangent_end,
        error_squared,
        path,
    )?;
    Ok(())
}

fn add_curve_to(
    curve: &[Point2; 4],
    path: &mut BezierPath,
    error_squared: f64,
    connects_corners: bool,
) -> Result<(), BezierError> {
    let start = path.nodes.last().map(BezierNode::point).unwrap_or(curve[0]);
    let tolerance = error_squared.sqrt();
    if connects_corners
        && line_contains_point(start, curve[3], curve[1], tolerance)
        && line_contains_point(start, curve[3], curve[2], tolerance)
    {
        path.line_to(curve[3])?;
    } else {
        path.curve_to(curve[1], curve[2], curve[3])?;
    }
    Ok(())
}

fn line_contains_point(start: Point2, end: Point2, point: Point2, tolerance: f64) -> bool {
    let padding = 2.0_f64.max(tolerance.ceil());
    if point.x < start.x.min(end.x) - padding
        || point.x > start.x.max(end.x) + padding
        || point.y < start.y.min(end.y) - padding
        || point.y > start.y.max(end.y) + padding
    {
        return false;
    }
    if start.x == end.x {
        return (point.x - start.x).abs() <= tolerance;
    }
    if start.y == end.y {
        return (point.y - start.y).abs() <= tolerance;
    }
    let slope = (start.y - end.y) / (start.x - end.x);
    let intercept = start.y - slope * start.x;
    let projected_x = (point.y - intercept) / slope;
    let projected_y = slope * point.x + intercept;
    (projected_x - point.x)
        .abs()
        .min((projected_y - point.y).abs())
        <= tolerance
}

fn left_tangent(points: &[Point2], end: usize) -> Point2 {
    (points[end + 1] - points[end]).normalized()
}

fn right_tangent(points: &[Point2], end: usize) -> Point2 {
    (points[end - 1] - points[end]).normalized()
}

fn center_tangent(points: &[Point2], center: usize) -> Point2 {
    ((points[center - 1] - points[center]) + (points[center] - points[center + 1]))
        .scale(0.5)
        .normalized()
}

fn chord_length_parameterize(points: &[Point2], first: usize, last: usize) -> Vec<f64> {
    let mut parameters = vec![0.0; last - first + 1];
    for index in first + 1..=last {
        parameters[index - first] =
            parameters[index - first - 1] + points[index].distance(points[index - 1]);
    }
    let total_length = parameters[last - first];
    if total_length > 0.0 {
        for parameter in &mut parameters {
            *parameter /= total_length;
        }
    }
    parameters
}

fn reparameterize(
    points: &[Point2],
    first: usize,
    last: usize,
    parameters: &[f64],
    curve: &[Point2; 4],
) -> Vec<f64> {
    (first..=last)
        .map(|index| newton_raphson_root_find(curve, points[index], parameters[index - first]))
        .collect()
}

fn newton_raphson_root_find(curve: &[Point2; 4], point: Point2, parameter: f64) -> f64 {
    let curve_at_parameter = evaluate_bezier(curve, parameter);
    let first_derivative = [
        (curve[1] - curve[0]).scale(3.0),
        (curve[2] - curve[1]).scale(3.0),
        (curve[3] - curve[2]).scale(3.0),
    ];
    let second_derivative = [
        (first_derivative[1] - first_derivative[0]).scale(2.0),
        (first_derivative[2] - first_derivative[1]).scale(2.0),
    ];
    let first_at_parameter = evaluate_bezier_slice(&first_derivative, parameter);
    let second_at_parameter = evaluate_bezier_slice(&second_derivative, parameter);
    let difference = curve_at_parameter - point;
    let numerator = difference.dot(first_at_parameter);
    let denominator =
        first_at_parameter.dot(first_at_parameter) + difference.dot(second_at_parameter);
    if denominator == 0.0 || !denominator.is_finite() {
        return parameter;
    }
    (parameter - numerator / denominator).clamp(0.0, 1.0)
}

fn compute_max_error(
    points: &[Point2],
    first: usize,
    last: usize,
    curve: &[Point2; 4],
    parameters: &[f64],
) -> (f64, usize) {
    let mut max_distance = 0.0;
    let mut split_point = first + (last - first) / 2;
    for index in first + 1..last {
        let difference = evaluate_bezier(curve, parameters[index - first]) - points[index];
        let distance = difference.distance_squared(Point2::default());
        if distance >= max_distance {
            max_distance = distance;
            split_point = index;
        }
    }
    (max_distance, split_point)
}

fn generate_bezier(
    points: &[Point2],
    first: usize,
    last: usize,
    _parameters: &[f64],
    tangent_start: Point2,
    tangent_end: Point2,
) -> [Point2; 4] {
    let start = points[first];
    let end = points[last];
    let distance = start.distance(end) / 3.0;
    [
        start,
        start + tangent_start.scale(distance),
        end + tangent_end.scale(distance),
        end,
    ]
}

fn evaluate_bezier(curve: &[Point2; 4], parameter: f64) -> Point2 {
    evaluate_bezier_slice(curve, parameter)
}

fn evaluate_bezier_slice<const N: usize>(control_points: &[Point2; N], parameter: f64) -> Point2 {
    let mut temporary = *control_points;
    for level in 1..N {
        for index in 0..N - level {
            temporary[index] =
                temporary[index].scale(1.0 - parameter) + temporary[index + 1].scale(parameter);
        }
    }
    temporary[0]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fits_empty_single_and_linear_strokes() {
        assert!(fit_bezier_path(&[], 1.0).unwrap().is_empty());

        let point = Point2::new(1.0, 2.0);
        let single = fit_bezier_path(&[point], 1.0).unwrap();
        assert_eq!(single.nodes.len(), 1);
        assert_eq!(single.nodes[0].point(), point);

        let line = fit_bezier_path(&[Point2::new(0.0, 0.0), Point2::new(10.0, 0.0)], 1.0).unwrap();
        assert_eq!(line.nodes.len(), 2);
        assert_eq!(line.nodes[1].point(), Point2::new(10.0, 0.0));
        assert_eq!(line.nodes[0].mask, C0_MASK);
    }

    #[test]
    fn smooth_stroke_produces_cubic_control_points() {
        let points = [
            Point2::new(0.0, 0.0),
            Point2::new(2.0, 3.0),
            Point2::new(4.0, 4.0),
            Point2::new(6.0, 3.0),
            Point2::new(8.0, 0.0),
        ];
        let path = fit_bezier_path(&points, 0.5).unwrap();

        assert!(path.nodes.len() >= 2);
        assert_ne!(path.nodes[0].mask & C2_MASK, 0);
        assert_ne!(path.nodes[1].mask & C1_MASK, 0);
    }

    #[test]
    fn preprocessing_preserves_endpoints_and_splits_sharp_corners() {
        let points = [
            Point2::new(0.0, 0.0),
            Point2::new(5.0, 0.0),
            Point2::new(10.0, 0.0),
            Point2::new(10.0, 5.0),
            Point2::new(10.0, 10.0),
        ];
        let reduced = reduce_noise(&points, 0.5);
        assert_eq!(reduced.first(), points.first());
        assert_eq!(reduced.last(), points.last());
        let segments = split_at_corners(&points, 45.0_f64.to_radians(), 1.0);
        assert_eq!(segments.len(), 2);
        assert_eq!(segments[0].last(), segments[1].first());
    }

    #[test]
    fn removes_close_points_but_keeps_final_endpoint() {
        let points = [
            Point2::new(0.0, 0.0),
            Point2::new(0.5, 0.0),
            Point2::new(3.0, 0.0),
            Point2::new(3.1, 0.0),
        ];
        assert_eq!(
            remove_close_points(&points, 1.0),
            [Point2::new(0.0, 0.0), Point2::new(3.1, 0.0)]
        );
    }

    #[test]
    fn rejects_invalid_tolerance_and_non_finite_samples() {
        assert_eq!(
            fit_bezier_path(&[], 0.0).unwrap_err(),
            BezierError::InvalidTolerance
        );
        assert_eq!(
            fit_bezier_path(&[Point2::new(f64::NAN, 1.0)], 1.0).unwrap_err(),
            BezierError::NonFinitePoint
        );
    }

    #[test]
    fn path_operations_report_invalid_states() {
        let mut path = BezierPath::default();
        assert_eq!(
            path.line_to(Point2::new(1.0, 1.0)),
            Err(BezierError::InvalidPathState)
        );
        assert_eq!(
            path.curve_to(
                Point2::new(1.0, 0.0),
                Point2::new(2.0, 0.0),
                Point2::new(3.0, 0.0)
            ),
            Err(BezierError::InvalidPathState)
        );

        path.move_to(Point2::new(0.0, 0.0)).unwrap();
        assert_eq!(
            path.move_to(Point2::new(1.0, 1.0)),
            Err(BezierError::InvalidPathState)
        );
    }

    #[test]
    fn curve_to_updates_colinearity_using_java_angle_difference() {
        let mut path = BezierPath::default();
        path.add(Point2::new(0.0, 0.0));
        path.nodes[0].mask = C1_MASK;
        path.nodes[0].control_points[1] = Point2::new(-1.0, 0.0);
        path.curve_to(
            Point2::new(1.0, 0.0),
            Point2::new(2.0, 0.0),
            Point2::new(3.0, 0.0),
        )
        .unwrap();
        assert!(path.nodes[0].keep_colinear);

        let mut path = BezierPath::default();
        path.add(Point2::new(0.0, 0.0));
        path.nodes[0].mask = C1_MASK;
        path.nodes[0].control_points[1] = Point2::new(-1.0, 0.001);
        path.curve_to(
            Point2::new(1.0, 0.001),
            Point2::new(2.0, 0.0),
            Point2::new(3.0, 0.0),
        )
        .unwrap();
        assert!(
            !path.nodes[0].keep_colinear,
            "the raw angle difference intentionally does not wrap across +/-PI"
        );
    }
}
