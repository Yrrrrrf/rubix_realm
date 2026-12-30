pub mod chaos;
pub mod orrery;
pub mod solids;
pub mod waves;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Experiment {
    #[default]
    Orrery,
    Waves,
    Chaos,
    Solids,
}

impl Experiment {
    pub const ALL: [Self; 4] = [Self::Orrery, Self::Waves, Self::Chaos, Self::Solids];

    pub fn id(self) -> &'static str {
        match self {
            Self::Orrery => "exp-orrery",
            Self::Waves => "exp-waves",
            Self::Chaos => "exp-chaos",
            Self::Solids => "exp-solids",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Orrery => "Orrery",
            Self::Waves => "Waves",
            Self::Chaos => "Chaos",
            Self::Solids => "Solids",
        }
    }

    /// The law each experiment is built on, as it appears in the rail.
    pub fn equation(self) -> &'static str {
        match self {
            Self::Orrery => "θ(t) = ωt + φ",
            Self::Waves => "h = Σ A sin(kr − ωt)",
            Self::Chaos => "dx/dt = σ(y − x)",
            Self::Solids => "V − E + F = 2",
        }
    }

    /// What you are looking at and what you can do with it.
    pub fn summary(self) -> &'static str {
        match self {
            Self::Orrery => {
                "Four planets and a moon on inclined circular orbits. Click a body to inspect it."
            }
            Self::Waves => {
                "Two steady sources interfere across the surface. Click it to drop a ripple."
            }
            Self::Chaos => "Two Lorenz trajectories start 0.0008 apart, then part ways for good.",
            Self::Solids => "Four of the five Platonic solids. Each one satisfies Euler's formula.",
        }
    }
}
