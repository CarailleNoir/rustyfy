pub struct Snippet {
    pub label: &'static str,
    pub about: &'static str,
    pub words: &'static str,
    pub path: &'static [&'static str],
    pub text: &'static str,
}

const fn snippet(
    label: &'static str,
    about: &'static str,
    words: &'static str,
    path: &'static [&'static str],
    text: &'static str,
) -> Snippet {
    Snippet {
        label,
        about,
        words,
        path,
        text,
    }
}

pub const SNIPPETS: &[Snippet] = &[
    snippet(
        "Décor aurore",
        "Un dégradé sombre et deux lumières qui suivent ta couleur principale",
        "lumiere aurore decor fond",
        &["backdrop"],
        r#"{
  "fill": ["window", "darker(panel, 30)"],
  "lights": [
    { "color": "accent 50%", "x": 12, "y": 5, "size": 55 },
    { "color": "spin(accent, 80) 45%", "x": 90, "y": 85, "size": 60 }
  ]
}"#,
    ),
    snippet(
        "Décor pochette",
        "La pochette du titre en cours, floutée, derrière toute la fenêtre",
        "cover flou decor fond",
        &["backdrop"],
        r#"{
  "source": "cover",
  "blur": 70,
  "saturation": 150,
  "dim": 30
}"#,
    ),
    snippet(
        "Décor ciel de nuit",
        "Des étoiles, une lune et un dégradé",
        "etoiles lune nuit decor fond",
        &["backdrop"],
        r##"{
  "fill": ["#05060f", "#141a3a"],
  "pattern": "stars",
  "pattern-fill": "#ffffff 55%",
  "pattern-size": 46,
  "shapes": [
    { "shape": "moon", "color": "#fff3d0 85%", "x": 84, "y": 20, "size": 4, "angle": 30 }
  ]
}"##,
    ),
    snippet(
        "Décor papier quadrillé",
        "Un quadrillage discret sur tout le fond",
        "grille motif papier decor fond",
        &["backdrop"],
        r#"{
  "pattern": "grid",
  "pattern-fill": "text 7%",
  "pattern-size": 28
}"#,
    ),
    snippet(
        "Verre liquide",
        "Des panneaux transparents, floutés, avec un effet loupe et un reflet",
        "glass apple liquid zones transparent",
        &["zones"],
        r#"{
  "all": {
    "fill": "panel 45%",
    "blur": 26,
    "saturation": 170,
    "refraction": 55,
    "shine": 60
  }
}"#,
    ),
    snippet(
        "Contours néon",
        "Un trait coloré et un halo autour de chaque bloc",
        "neon contour halo bordure zones",
        &["zones"],
        r#"{
  "all": {
    "border": 1,
    "border-fill": "accent 70%",
    "shadow": 22,
    "shadow-fill": "accent 25%"
  }
}"#,
    ),
    snippet(
        "Éléments en verre",
        "Des boutons et des cartes transparents avec un reflet",
        "glass boutons parts verre",
        &["parts"],
        r#"{
  "all": {
    "fill": "text 9%",
    "shine": 40
  }
}"#,
    ),
    snippet(
        "Bouton lecture en dégradé",
        "Deux couleurs et une ombre sous le bouton",
        "play degrade bouton",
        &["parts", "play"],
        r#"{
  "fill": ["accent", "spin(accent, 50)"],
  "angle": 135,
  "shadow": 14,
  "shadow-fill": "accent 45%"
}"#,
    ),
    snippet(
        "Barre de lecture flottante",
        "Détachée du bord, moins large, arrondie",
        "flottante player ile dock",
        &["layout"],
        r#"{
  "player-margin": 12,
  "player-width": 82
}"#,
    ),
    snippet(
        "Progression en dégradé",
        "Une barre plus épaisse avec deux couleurs",
        "barre progression degrade",
        &["bars"],
        r#"{
  "height": 6,
  "radius": 3,
  "fill": ["accent", "spin(accent, 60)"],
  "knob": "always"
}"#,
    ),
    snippet(
        "Une seule couleur à changer",
        "Toute la palette calculée depuis une variable",
        "palette variable couleur automatique",
        &["colors"],
        r#"{
  "accent": "cover",
  "on-accent": "readable(accent)",
  "window": "darker(soft(accent, 40), 92)",
  "panel": "darker(soft(accent, 40), 86)",
  "surface": "darker(soft(accent, 40), 78)",
  "raised": "darker(soft(accent, 40), 70)",
  "menu": "darker(soft(accent, 40), 76)",
  "selected": "darker(soft(accent, 40), 62)"
}"#,
    ),
    snippet(
        "Une lumière",
        "Une tache de lumière douce",
        "lumiere",
        &["backdrop", "lights", "+"],
        r#"{ "color": "accent 50%", "x": 50, "y": 20, "size": 50 }"#,
    ),
    snippet(
        "Un rond",
        "Un rond plein posé sur le fond",
        "forme cercle rond",
        &["backdrop", "shapes", "+"],
        r#"{ "shape": "circle", "color": "accent 30%", "x": 80, "y": 25, "size": 10 }"#,
    ),
    snippet(
        "Une étoile",
        "Une étoile un peu penchée",
        "forme etoile star",
        &["backdrop", "shapes", "+"],
        r#"{ "shape": "star", "color": "accent 40%", "x": 20, "y": 30, "size": 6, "angle": 12 }"#,
    ),
];
