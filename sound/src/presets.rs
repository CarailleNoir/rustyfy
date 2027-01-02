use crate::curve::Bands;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Preset {
    pub name: &'static str,
    pub about: &'static str,
    pub bands: Bands,
}

pub const PRESETS: [Preset; 14] = [
    Preset {
        name: "Plat",
        about: "Le son d’origine",
        bands: [0.0; 10],
    },
    Preset {
        name: "Basses +",
        about: "Des basses plus présentes, le reste intact",
        bands: [6.0, 6.0, 4.5, 2.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    Preset {
        name: "Basses −",
        about: "Pour une pièce ou un casque qui résonne",
        bands: [-6.0, -5.0, -4.0, -2.0, -0.5, 0.0, 0.0, 0.0, 0.0, 0.0],
    },
    Preset {
        name: "Aigus +",
        about: "Plus de détail et d’air",
        bands: [0.0, 0.0, 0.0, 0.0, 0.0, 0.5, 1.5, 3.0, 4.5, 5.0],
    },
    Preset {
        name: "Voix",
        about: "Chant et paroles devant",
        bands: [-3.0, -2.5, -1.5, 0.0, 1.0, 2.5, 3.5, 3.0, 1.0, 0.0],
    },
    Preset {
        name: "Rap",
        about: "Basses lourdes, voix nette",
        bands: [5.0, 5.5, 3.0, 0.0, -1.5, 0.0, 1.5, 2.0, 2.0, 1.5],
    },
    Preset {
        name: "Électro",
        about: "Grosses basses et aigus brillants",
        bands: [5.0, 5.0, 2.5, 0.0, -1.5, -0.5, 1.0, 2.0, 3.5, 4.0],
    },
    Preset {
        name: "Phonk",
        about: "808 au premier plan, cloches claires",
        bands: [6.5, 6.0, 2.0, -1.0, -2.0, 0.0, 1.5, 2.5, 2.0, 1.0],
    },
    Preset {
        name: "Pop",
        about: "Équilibré et vivant",
        bands: [0.5, 1.5, 1.5, 0.5, 0.0, 0.5, 1.5, 2.0, 2.0, 1.5],
    },
    Preset {
        name: "Rock",
        about: "Batterie et guitares en avant",
        bands: [3.5, 3.0, 1.5, 0.0, -1.0, 0.0, 1.5, 3.0, 3.0, 2.5],
    },
    Preset {
        name: "Acoustique",
        about: "Guitare, piano et petites salles",
        bands: [1.0, 1.5, 1.5, 0.5, 0.0, 0.5, 1.5, 2.0, 2.0, 1.5],
    },
    Preset {
        name: "Classique",
        about: "Large et doux",
        bands: [1.5, 1.5, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 2.5],
    },
    Preset {
        name: "Petites enceintes",
        about: "PC portable et téléphone : moins de grave perdu",
        bands: [-8.0, -4.0, 2.5, 3.5, 1.5, 0.0, 1.0, 2.0, 2.0, 1.0],
    },
    Preset {
        name: "Nuit",
        about: "Basses calmées pour les voisins",
        bands: [-8.0, -6.0, -3.5, -1.0, 0.0, 1.0, 1.5, 1.0, -1.0, -2.0],
    },
];
