//! `--steps` parsing: `f012:d=2,m=-1`, several frames separated by `;` or
//! by repeating the flag. The frame key is a frame id (`f012`), a frame
//! number (`12`), a file name, or `*` for every frame. Values are absolute
//! step counts (the readout, in the step convention), not increments.

use halid_core::{LabControl, LabCorrection, StepConvention};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StepSpec {
    pub frame: String,
    /// Controls to set; controls not mentioned keep their value.
    pub values: Vec<(LabControl, i32)>,
}

impl StepSpec {
    /// Apply onto an existing correction (values clamp to the §5.2 range),
    /// the values read in `convention` (FR-LAB-05).
    pub fn apply(&self, mut lab: LabCorrection, convention: &StepConvention) -> LabCorrection {
        for &(c, v) in &self.values {
            lab.set(c, v * convention.sign(c));
        }
        lab
    }
}

pub fn parse(arg: &str) -> Result<Vec<StepSpec>, String> {
    arg.split(';')
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(parse_one)
        .collect()
}

fn parse_one(s: &str) -> Result<StepSpec, String> {
    let (frame, list) = s
        .split_once(':')
        .ok_or_else(|| format!("'{s}': expected FRAME:k=v[,k=v...], e.g. f012:d=2,m=-1"))?;
    let frame = frame.trim();
    if frame.is_empty() {
        return Err(format!("'{s}': missing frame"));
    }
    let mut values = Vec::new();
    for kv in list.split(',').map(str::trim).filter(|s| !s.is_empty()) {
        let (k, v) = kv
            .split_once('=')
            .ok_or_else(|| format!("'{kv}': expected k=v"))?;
        let control = LabControl::parse(k)
            .ok_or_else(|| format!("'{k}': unknown control (use d, c, m, y, k or s)"))?;
        let v = v.trim().strip_prefix('+').unwrap_or(v.trim());
        let n: i32 = v
            .parse()
            .map_err(|_| format!("'{kv}': value must be an integer"))?;
        if n.abs() > control.limit() {
            return Err(format!(
                "'{kv}': {control:?} is limited to ±{}",
                control.limit()
            ));
        }
        values.push((control, n));
    }
    if values.is_empty() {
        return Err(format!("'{s}': no steps given"));
    }
    Ok(StepSpec {
        frame: frame.to_string(),
        values,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_exit_criterion_example() {
        let s = parse("f012:d=2,m=-1").unwrap();
        assert_eq!(
            s,
            vec![StepSpec {
                frame: "f012".into(),
                values: vec![(LabControl::D, 2), (LabControl::M, -1)]
            }]
        );
        let lab = s[0].apply(
            LabCorrection {
                y: 1,
                ..Default::default()
            },
            &StepConvention::default(),
        );
        assert_eq!(
            lab,
            LabCorrection {
                d: 2,
                m: -1,
                y: 1,
                ..Default::default()
            }
        );
        // Read the other way round (FR-LAB-05), they are saved in print density.
        let inverted = StepConvention {
            invert_density: true,
            ..Default::default()
        };
        assert_eq!(
            s[0].apply(LabCorrection::default(), &inverted),
            LabCorrection {
                d: -2,
                m: -1,
                ..Default::default()
            }
        );
    }

    #[test]
    fn several_frames_and_signs() {
        let s = parse("f001:c=+3; 7:K=-2 ;*:y=1,s=-5").unwrap();
        assert_eq!(s.len(), 3);
        assert_eq!(
            s[2].values,
            vec![(LabControl::Y, 1), (LabControl::S, -5)],
            "saturation too"
        );
        assert_eq!(s[1].frame, "7");
        assert_eq!(s[1].values, vec![(LabControl::K, -2)]);
        assert_eq!(s[0].values, vec![(LabControl::C, 3)]);
    }

    #[test]
    fn rejects_bad_input() {
        for bad in [
            "f012",
            "f012:",
            "f012:x=1",
            "f012:d=two",
            ":d=1",
            "f1:k=11",
            "f1:d=41",
            "f1:s=41",
        ] {
            assert!(parse(bad).is_err(), "{bad}");
        }
    }
}
