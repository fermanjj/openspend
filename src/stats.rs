/// Calculate the mean of a slice of f64 values.
pub fn mean(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.iter().sum::<f64>() / values.len() as f64
}

/// Calculate the median of a slice of f64 values.
pub fn median(values: &[f64]) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    if n.is_multiple_of(2) {
        (sorted[n / 2 - 1] + sorted[n / 2]) / 2.0
    } else {
        sorted[n / 2]
    }
}

/// Calculate a percentile (0.0 to 1.0) using linear interpolation.
pub fn percentile(values: &[f64], p: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    let mut sorted = values.to_vec();
    sorted.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let n = sorted.len();
    if n == 1 {
        return sorted[0];
    }
    let rank = p * (n - 1) as f64;
    let lower = rank.floor() as usize;
    let upper = rank.ceil() as usize;
    let frac = rank - lower as f64;
    if upper >= n {
        sorted[n - 1]
    } else {
        sorted[lower] * (1.0 - frac) + sorted[upper] * frac
    }
}

/// Calculate interquartile range (Q3 - Q1).
#[allow(dead_code)]
pub fn iqr(values: &[f64]) -> f64 {
    percentile(values, 0.75) - percentile(values, 0.25)
}

/// Calculate population standard deviation.
pub fn stddev(values: &[f64]) -> f64 {
    if values.len() < 2 {
        return 0.0;
    }
    let m = mean(values);
    let variance = values.iter().map(|v| (v - m).powi(2)).sum::<f64>() / values.len() as f64;
    variance.sqrt()
}

/// Calculate the final value of an exponentially weighted moving average.
/// half_life is in the same units as the spacing between values (typically days).
pub fn ewma(values: &[f64], half_life: f64) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    if values.len() == 1 {
        return values[0];
    }
    let alpha = 1.0 - 0.5_f64.powf(1.0 / half_life);
    let mut result = values[0];
    for &v in &values[1..] {
        result = alpha * v + (1.0 - alpha) * result;
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_mean() {
        assert!((mean(&[1.0, 2.0, 3.0, 4.0, 5.0]) - 3.0).abs() < 1e-10);
        assert_eq!(mean(&[]), 0.0);
    }

    #[test]
    fn test_median_odd() {
        assert!((median(&[1.0, 3.0, 2.0]) - 2.0).abs() < 1e-10);
    }

    #[test]
    fn test_median_even() {
        assert!((median(&[1.0, 2.0, 3.0, 4.0]) - 2.5).abs() < 1e-10);
    }

    #[test]
    fn test_percentile() {
        let vals = vec![1.0, 2.0, 3.0, 4.0, 5.0];
        assert!((percentile(&vals, 0.0) - 1.0).abs() < 1e-10);
        assert!((percentile(&vals, 1.0) - 5.0).abs() < 1e-10);
        assert!((percentile(&vals, 0.5) - 3.0).abs() < 1e-10);
    }

    #[test]
    fn test_iqr() {
        let vals = vec![1.0, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0, 8.0];
        let q1 = percentile(&vals, 0.25);
        let q3 = percentile(&vals, 0.75);
        assert!((iqr(&vals) - (q3 - q1)).abs() < 1e-10);
    }

    #[test]
    fn test_stddev() {
        let vals = vec![2.0, 4.0, 4.0, 4.0, 5.0, 5.0, 7.0, 9.0];
        assert!((stddev(&vals) - 2.0).abs() < 0.01);
    }

    #[test]
    fn test_ewma() {
        // With very large half_life, EWMA approaches the first value
        let vals = vec![10.0, 20.0, 30.0];
        let result = ewma(&vals, 1000.0);
        assert!(result < 15.0); // Should be close to first value

        // With half_life=1, EWMA weights recent values heavily
        let result2 = ewma(&vals, 1.0);
        assert!(result2 > 20.0);
    }
}
