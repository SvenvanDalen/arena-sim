//! Een klein neuraal netwerk: wat een deelnemer waarneemt gaat erin, een voorkeur per
//! actie komt eruit. De gewichten worden geleerd door `examples/leer.rs`.

/// Aantal waarnemingen.
pub const INPUTS: usize = 26;
const HIDDEN: usize = 16;
/// Aantal acties: negen doelen om naartoe te lopen en vier reacties op een tegenstander.
pub const OUTPUTS: usize = 13;
/// Aantal gewichten van het netwerk.
pub const WEIGHTS: usize = (INPUTS + 1) * HIDDEN + (HIDDEN + 1) * OUTPUTS;

#[derive(Debug, PartialEq)]
pub struct Brain {
    weights: Vec<f32>,
}

impl Brain {
    pub fn new(weights: Vec<f32>) -> Option<Brain> {
        (weights.len() == WEIGHTS && weights.iter().all(|w| w.is_finite())).then_some(Brain { weights })
    }

    /// Het meegeleverde, getrainde netwerk.
    pub fn trained() -> Brain {
        Brain::parse(include_str!("brein.txt")).expect("src/brein.txt past bij het netwerk")
    }

    pub fn parse(text: &str) -> Option<Brain> {
        Brain::new(text.split_whitespace().map(str::parse).collect::<Result<_, _>>().ok()?)
    }

    pub fn to_text(&self) -> String {
        self.weights.iter().map(|w| format!("{w}\n")).collect()
    }

    pub fn think(&self, input: &[f32; INPUTS]) -> [f32; OUTPUTS] {
        let (first, second) = self.weights.split_at((INPUTS + 1) * HIDDEN);
        let mut hidden = [0.0; HIDDEN];
        layer(first, input, &mut hidden);
        // Zonder tanh: deze knik geeft op elk platform precies dezelfde uitkomst.
        for h in &mut hidden {
            *h /= 1.0 + h.abs();
        }
        let mut output = [0.0; OUTPUTS];
        layer(second, &hidden, &mut output);
        output
    }
}

/// Elke uitgang heeft een gewicht per ingang en een eigen drempel.
fn layer(weights: &[f32], input: &[f32], output: &mut [f32]) {
    for (out, row) in output.iter_mut().zip(weights.chunks_exact(input.len() + 1)) {
        *out = row[input.len()] + row.iter().zip(input).map(|(w, x)| w * x).sum::<f32>();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn netwerk_overleeft_opslaan_en_inlezen() {
        let brain = Brain::new((0..WEIGHTS).map(|i| (i as f32 * 0.37).sin()).collect()).unwrap();
        assert_eq!(Brain::parse(&brain.to_text()), Some(brain));
    }

    #[test]
    fn verkeerd_aantal_gewichten_wordt_geweigerd() {
        assert_eq!(Brain::new(vec![0.0; 3]), None);
        assert_eq!(Brain::parse("1.0 onzin"), None);
    }

    #[test]
    fn drempels_bepalen_de_uitkomst_zonder_waarneming() {
        let mut weights = vec![0.0; WEIGHTS];
        weights[WEIGHTS - 1] = 2.0;
        let out = Brain::new(weights).unwrap().think(&[0.0; INPUTS]);
        assert_eq!(out[OUTPUTS - 1], 2.0);
        assert!(out[..OUTPUTS - 1].iter().all(|&v| v == 0.0));
    }
}
