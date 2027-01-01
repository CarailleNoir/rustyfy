use super::{Chapter, Kind, Member, Setting};
use crate::{MOST_LIGHTS, MOST_SHAPES};

const PX: &str = "px";
const SHARE: &str = "%";
const TURN: &str = "degrés";

const fn set(
    key: &'static str,
    kind: Kind,
    usual: &'static str,
    label: &'static str,
    about: &'static str,
) -> Setting {
    Setting {
        key,
        kind,
        usual,
        label,
        about,
        needed: false,
    }
}

const fn need(key: &'static str, kind: Kind, label: &'static str, about: &'static str) -> Setting {
    Setting {
        key,
        kind,
        usual: "obligatoire",
        label,
        about,
        needed: true,
    }
}

const fn member(
    key: &'static str,
    name: &'static str,
    label: &'static str,
    settings: &'static [Setting],
) -> Member {
    Member {
        key,
        name,
        label,
        settings,
    }
}

const fn number(least: u16, most: u16, unit: &'static str) -> Kind {
    Kind::Number(least, most, unit)
}

pub const LIGHT: &[Setting] = &[
    need(
        "color",
        Kind::Ink,
        "Couleur",
        "Couleur de la lumière, avec un % pour la doser",
    ),
    need(
        "x",
        number(0, 100, SHARE),
        "Position horizontale",
        "0 = tout à gauche, 100 = tout à droite",
    ),
    need(
        "y",
        number(0, 100, SHARE),
        "Position verticale",
        "0 = tout en haut, 100 = tout en bas",
    ),
    need(
        "size",
        number(5, 150, SHARE),
        "Taille",
        "Rayon, en % de la largeur de la fenêtre",
    ),
];

pub const FIGURE: &[Setting] = &[
    need(
        "shape",
        Kind::Choice(&[
            ("circle", "Un rond plein"),
            ("ring", "Un cercle vide"),
            ("square", "Un carré plein"),
            ("frame", "Un carré vide"),
            ("triangle", "Un triangle"),
            ("hexagon", "Un hexagone"),
            ("star", "Une étoile à cinq branches"),
            ("heart", "Un cœur"),
            ("line", "Un trait"),
            ("moon", "Un croissant de lune"),
        ]),
        "Forme",
        "Ce qui est dessiné",
    ),
    need(
        "color",
        Kind::Ink,
        "Couleur",
        "Couleur de la forme, avec un % pour la doser",
    ),
    need(
        "x",
        number(0, 100, SHARE),
        "Position horizontale",
        "0 = tout à gauche, 100 = tout à droite",
    ),
    need(
        "y",
        number(0, 100, SHARE),
        "Position verticale",
        "0 = tout en haut, 100 = tout en bas",
    ),
    need(
        "size",
        number(1, 150, SHARE),
        "Taille",
        "Rayon, en % de la largeur de la fenêtre",
    ),
    set(
        "angle",
        number(0, 360, TURN),
        "0",
        "Rotation",
        "Tourne la forme sur elle-même",
    ),
    set(
        "width",
        number(1, 80, PX),
        "3",
        "Épaisseur du trait",
        "Seulement pour ring, frame et line",
    ),
    set(
        "blur",
        number(0, 100, PX),
        "0",
        "Flou",
        "Rend les bords doux",
    ),
];

const TOP: &[Setting] = &[
    need(
        "name",
        Kind::Line(32),
        "Nom",
        "Le nom du thème, le seul réglage obligatoire",
    ),
    set(
        "author",
        Kind::Line(32),
        "vide",
        "Auteur",
        "Ton pseudo, obligatoire pour publier",
    ),
    set(
        "description",
        Kind::Line(100),
        "vide",
        "Description",
        "Le thème en une phrase",
    ),
    set(
        "font",
        Kind::Font,
        "celle de Spotify",
        "Police",
        "Police de tous les textes. Elle doit être installée sur le PC, sinon celle de Spotify est gardée",
    ),
];

const COLORS: &[Setting] = &[
    set(
        "accent",
        Kind::Color,
        "#1ed760",
        "Couleur principale",
        "Bouton lecture, titre en cours, éléments actifs",
    ),
    set(
        "on-accent",
        Kind::Color,
        "#000000",
        "Icône sur la principale",
        "Le triangle posé dans le bouton lecture",
    ),
    set(
        "window",
        Kind::Color,
        "#000000",
        "Fenêtre",
        "Tout au fond, derrière les panneaux",
    ),
    set(
        "panel",
        Kind::Color,
        "#121212",
        "Panneaux",
        "Bibliothèque, page et côté droit",
    ),
    set("text", Kind::Color, "#ffffff", "Texte", "Titres et boutons"),
    set(
        "subdued",
        Kind::Color,
        "#b3b3b3",
        "Texte secondaire",
        "Artistes, durées, détails",
    ),
    set(
        "surface",
        Kind::Color,
        "#1f1f1f",
        "Surfaces",
        "Recherche et boutons ronds",
    ),
    set(
        "raised",
        Kind::Color,
        "#2a2a2a",
        "Surfaces au survol",
        "Quand la souris passe dessus",
    ),
    set(
        "menu",
        Kind::Color,
        "#282828",
        "Menus",
        "Clic droit et boîtes de dialogue",
    ),
    set(
        "selected",
        Kind::Color,
        "#474747",
        "Sélection",
        "La playlist ouverte, sous la souris",
    ),
    set(
        "track",
        Kind::Color,
        "#4d4d4d",
        "Barres vides",
        "Partie vide du volume et de la progression",
    ),
];

const LETTERS: &[Setting] = &[
    set(
        "title-font",
        Kind::Font,
        "comme font",
        "Police des titres",
        "Police des grands titres seulement",
    ),
    set(
        "title-weight",
        number(400, 900, ""),
        "700",
        "Épaisseur des titres",
        "400 = fin, 700 = gras, 900 = très gras",
    ),
    set(
        "title-case",
        Kind::Choice(&[
            ("normal", "Comme écrit"),
            ("upper", "TOUT EN MAJUSCULES"),
            ("lower", "tout en minuscules"),
        ]),
        "normal",
        "Majuscules des titres",
        "Change l’écriture des grands titres",
    ),
    set(
        "title-spacing",
        number(0, 12, PX),
        "0",
        "Espace entre les lettres",
        "Écarte les lettres des grands titres",
    ),
    set(
        "title-italic",
        Kind::Switch,
        "false",
        "Titres en italique",
        "Penche les grands titres",
    ),
    set(
        "weight",
        number(300, 700, ""),
        "400",
        "Épaisseur des textes",
        "Pour tous les textes simples",
    ),
    set(
        "size",
        number(85, 115, SHARE),
        "100",
        "Taille des textes",
        "Agrandit ou réduit tous les textes",
    ),
];

const SHAPES: &[Setting] = &[
    set(
        "panels",
        number(0, 40, PX),
        "8",
        "Arrondi des panneaux",
        "0 = carré",
    ),
    set(
        "covers",
        number(0, 40, PX),
        "4",
        "Arrondi des pochettes",
        "0 = carré",
    ),
    set(
        "cover-style",
        Kind::Choice(&[
            ("square", "Carrée, avec l’arrondi de covers"),
            ("circle", "Ronde"),
            ("disc", "Comme un disque vinyle, avec un trou au milieu"),
        ]),
        "square",
        "Forme des pochettes",
        "Change toutes les pochettes de l’application",
    ),
    set(
        "buttons",
        number(0, 24, PX),
        "16",
        "Arrondi des boutons",
        "0 = carré, 16 et plus = rond",
    ),
    set(
        "gap",
        number(0, 32, PX),
        "8",
        "Espace entre les panneaux",
        "0 = collés",
    ),
    set(
        "rows",
        number(48, 72, PX),
        "56",
        "Hauteur des lignes",
        "Lignes de titres et de la bibliothèque",
    ),
    set(
        "cards",
        number(120, 200, PX),
        "154",
        "Taille des pochettes",
        "Albums et playlists en grille",
    ),
    set(
        "icons",
        number(80, 130, SHARE),
        "100",
        "Taille des icônes",
        "Agrandit ou réduit toutes les icônes",
    ),
];

const LAYOUT: &[Setting] = &[
    set(
        "library",
        Kind::Choice(&[("left", "À gauche"), ("right", "À droite")]),
        "left",
        "Côté de la bibliothèque",
        "Le panneau de droite passe de l’autre côté",
    ),
    set(
        "library-width",
        number(260, 460, PX),
        "automatique",
        "Largeur de la bibliothèque",
        "Sans ce réglage, elle suit la taille de la fenêtre",
    ),
    set(
        "side-width",
        number(280, 460, PX),
        "automatique",
        "Largeur du panneau de droite",
        "Sans ce réglage, elle suit la taille de la fenêtre",
    ),
    set(
        "player",
        Kind::Choice(&[("bottom", "En bas"), ("top", "En haut, sous la recherche")]),
        "bottom",
        "Place de la barre de lecture",
        "En bas ou en haut de la fenêtre",
    ),
    set(
        "player-height",
        number(72, 120, PX),
        "88",
        "Hauteur de la barre de lecture",
        "Plus haute = pochette plus grande",
    ),
    set(
        "player-width",
        number(50, 100, SHARE),
        "100",
        "Largeur de la barre de lecture",
        "En % de la fenêtre",
    ),
    set(
        "player-margin",
        number(0, 40, PX),
        "0",
        "Barre de lecture détachée",
        "Elle flotte au-dessus du bord",
    ),
    set(
        "player-order",
        Kind::Choice(&[
            ("classic", "Titre, boutons, volume"),
            ("controls-first", "Boutons à gauche, titre au milieu"),
            ("mirror", "Volume, boutons, titre"),
        ]),
        "classic",
        "Ordre de la barre de lecture",
        "Change les blocs de place",
    ),
    set(
        "player-progress",
        Kind::Choice(&[
            ("inside", "Sous les boutons, avec les durées"),
            ("edge", "Un trait sur tout le bord de la barre"),
        ]),
        "inside",
        "Place de la progression",
        "Où se trouve la barre du temps",
    ),
    set(
        "page-margin",
        number(16, 80, PX),
        "40",
        "Marge des pages",
        "Espace sur les côtés de l’accueil et des pages",
    ),
    set(
        "header",
        Kind::Choice(&[
            ("side", "Pochette à gauche, titre à côté"),
            ("center", "Pochette au milieu, titre dessous"),
        ]),
        "side",
        "Haut des playlists",
        "Comment la pochette et le titre sont posés",
    ),
    set(
        "gradients",
        Kind::Switch,
        "true",
        "Dégradés",
        "Le haut des pages prend la couleur de la pochette",
    ),
    set(
        "captions",
        Kind::Choice(&[
            ("windows", "Comme Windows"),
            ("dots", "Trois pastilles de couleur"),
        ]),
        "windows",
        "Boutons de la fenêtre",
        "Réduire, agrandir, fermer",
    ),
    set(
        "hide",
        Kind::Words(&[
            ("shortcuts", "Les raccourcis en haut de l’accueil"),
            ("numbers", "Les numéros devant les titres"),
            ("album", "La colonne album"),
            ("explicit", "Le petit E des titres explicites"),
            ("artist", "La fiche de l’artiste à droite"),
        ]),
        "rien",
        "Éléments cachés",
        "Enlève ce que tu ne veux pas voir",
    ),
];

const BACKDROP: &[Setting] = &[
    set(
        "source",
        Kind::Choice(&[
            (
                "colors",
                "Les couleurs, lumières, formes et motif choisis plus bas",
            ),
            (
                "cover",
                "La pochette du titre en cours, floutée, qui change à chaque titre",
            ),
        ]),
        "colors",
        "Fond",
        "Ce qui est peint en premier",
    ),
    set(
        "fill",
        Kind::Inks,
        "window",
        "Couleurs",
        "Une couleur, ou un dégradé de 2 à 5 couleurs",
    ),
    set(
        "gradient",
        Kind::Choice(&[
            ("linear", "En ligne droite"),
            ("radial", "En rond, depuis le milieu"),
            ("conic", "En éventail, autour du milieu"),
        ]),
        "linear",
        "Type de dégradé",
        "Comment les couleurs de fill se suivent",
    ),
    set(
        "angle",
        number(0, 360, TURN),
        "180",
        "Direction du dégradé",
        "180 = de haut en bas, 90 = vers la droite",
    ),
    set(
        "lights",
        Kind::List(LIGHT, MOST_LIGHTS),
        "aucune",
        "Lumières",
        "Des taches de lumière douces posées sur le fond",
    ),
    set(
        "shapes",
        Kind::List(FIGURE, MOST_SHAPES),
        "aucune",
        "Formes",
        "Des dessins posés sur le fond : ronds, étoiles, lunes…",
    ),
    set(
        "pattern",
        Kind::Choice(&[
            ("none", "Aucun"),
            ("dots", "Des points"),
            ("grid", "Un quadrillage"),
            ("lines", "Des lignes"),
            ("waves", "Des vagues"),
            ("zigzag", "Des zigzags"),
            ("checker", "Un damier"),
            ("crosses", "Des petites croix"),
            ("rings", "Des cercles"),
            ("hexagons", "Des alvéoles"),
            ("triangles", "Des triangles"),
            ("bricks", "Des briques"),
            ("stars", "Un ciel étoilé"),
        ]),
        "none",
        "Motif",
        "Un dessin répété sur tout le fond",
    ),
    set(
        "pattern-fill",
        Kind::Ink,
        "text 8%",
        "Couleur du motif",
        "Reste discret : 5 à 15 % suffisent souvent",
    ),
    set(
        "pattern-size",
        number(6, 160, PX),
        "24",
        "Taille du motif",
        "Distance entre deux dessins",
    ),
    set(
        "pattern-width",
        number(1, 24, PX),
        "1",
        "Épaisseur du motif",
        "Largeur des traits ou des points",
    ),
    set(
        "pattern-angle",
        number(0, 360, TURN),
        "0",
        "Rotation du motif",
        "45 pour des diagonales",
    ),
    set(
        "vignette",
        number(0, 100, SHARE),
        "0",
        "Bords assombris",
        "Fonce les coins de la fenêtre",
    ),
    set(
        "dim",
        number(0, 100, SHARE),
        "0",
        "Voile",
        "Couche de la couleur window par-dessus le fond",
    ),
    set(
        "grain",
        number(0, 100, SHARE),
        "0",
        "Grain",
        "Grain de pellicule photo",
    ),
    set(
        "blur",
        number(0, 100, PX),
        "60",
        "Flou de la pochette",
        "Seulement avec source : cover",
    ),
    set(
        "saturation",
        number(0, 250, SHARE),
        "100",
        "Couleurs de la pochette",
        "0 = gris, 200 = très vives. Seulement avec source : cover",
    ),
];

const PANE: &[Setting] = &[
    set(
        "fill",
        Kind::Inks,
        "panel",
        "Teinte",
        "Posée sur le verre. Avec un petit %, on voit à travers",
    ),
    set(
        "angle",
        number(0, 360, TURN),
        "180",
        "Direction du dégradé",
        "180 = de haut en bas, 90 = vers la droite",
    ),
    set(
        "blur",
        number(0, 80, PX),
        "0",
        "Flou du verre",
        "Floute ce qu’il y a derrière",
    ),
    set(
        "saturation",
        number(0, 250, SHARE),
        "100",
        "Couleurs derrière le verre",
        "180 = effet Apple",
    ),
    set(
        "refraction",
        number(0, 100, SHARE),
        "0",
        "Effet loupe",
        "Déforme le fond sur les bords",
    ),
    set(
        "shine",
        number(0, 100, SHARE),
        "0",
        "Reflet",
        "Lumière sur le contour",
    ),
    set(
        "border",
        number(0, 4, PX),
        "0",
        "Épaisseur du contour",
        "0 = pas de contour",
    ),
    set(
        "border-fill",
        Kind::Ink,
        "text 15%",
        "Couleur du contour",
        "Visible seulement avec border",
    ),
    set(
        "shadow",
        number(0, 60, PX),
        "0",
        "Ombre",
        "Taille de l’ombre autour",
    ),
    set(
        "shadow-fill",
        Kind::Ink,
        "#000000 40%",
        "Couleur de l’ombre",
        "Une couleur vive donne un halo",
    ),
    set(
        "radius",
        number(0, 44, PX),
        "shape.panels",
        "Arrondi",
        "Seulement pour cette zone",
    ),
    set(
        "text",
        Kind::Ink,
        "text",
        "Texte",
        "Couleur des textes, seulement dans cette zone",
    ),
    set(
        "subdued",
        Kind::Ink,
        "subdued",
        "Texte secondaire",
        "Seulement dans cette zone",
    ),
    set(
        "accent",
        Kind::Ink,
        "accent",
        "Couleur principale",
        "Seulement dans cette zone",
    ),
];

const STYLE: &[Setting] = &[
    set("fill", Kind::Inks, "selon l’élément", "Fond", "Au repos"),
    set(
        "hover",
        Kind::Inks,
        "fill, un peu plus fort",
        "Fond au survol",
        "Sous la souris",
    ),
    set(
        "active",
        Kind::Inks,
        "selon l’élément",
        "Fond choisi",
        "Quand l’élément est sélectionné",
    ),
    set(
        "text",
        Kind::Ink,
        "text",
        "Texte",
        "Couleur du texte et des icônes",
    ),
    set(
        "text-hover",
        Kind::Ink,
        "comme text",
        "Texte au survol",
        "Sous la souris",
    ),
    set(
        "text-active",
        Kind::Ink,
        "choisie pour se lire",
        "Texte choisi",
        "Quand l’élément est sélectionné",
    ),
    set(
        "angle",
        number(0, 360, TURN),
        "180",
        "Direction du dégradé",
        "180 = de haut en bas, 90 = vers la droite",
    ),
    set(
        "shine",
        number(0, 100, SHARE),
        "0",
        "Reflet",
        "Lumière en haut, avec un contour clair",
    ),
    set(
        "border",
        number(0, 4, PX),
        "0",
        "Épaisseur du contour",
        "0 = pas de contour",
    ),
    set(
        "border-fill",
        Kind::Ink,
        "text 45%",
        "Couleur du contour",
        "Visible seulement avec border",
    ),
    set(
        "shadow",
        number(0, 40, PX),
        "0",
        "Ombre",
        "À garder pour des fonds pleins",
    ),
    set(
        "shadow-fill",
        Kind::Ink,
        "#000000 30%",
        "Couleur de l’ombre",
        "Une couleur vive donne un halo",
    ),
    set(
        "radius",
        number(0, 44, PX),
        "selon shape",
        "Arrondi",
        "Seulement pour cet élément",
    ),
];

const EDGING: &[Setting] = &[
    set(
        "border",
        number(0, 6, PX),
        "0",
        "Épaisseur du contour",
        "0 = pas de contour",
    ),
    set(
        "border-fill",
        Kind::Ink,
        "text 20%",
        "Couleur du contour",
        "Visible seulement avec border",
    ),
    set(
        "shadow",
        number(0, 40, PX),
        "0",
        "Ombre",
        "Taille de l’ombre sous les pochettes",
    ),
    set(
        "shadow-fill",
        Kind::Ink,
        "#000000 50%",
        "Couleur de l’ombre",
        "Une couleur vive donne un halo",
    ),
];

const NOTES: &[Setting] = &[
    set(
        "fill",
        Kind::Ink,
        "selon l’élément",
        "Fond",
        "Couleur de la bulle",
    ),
    set(
        "text",
        Kind::Ink,
        "selon l’élément",
        "Texte",
        "Couleur du texte",
    ),
    set(
        "border",
        number(0, 4, PX),
        "selon l’élément",
        "Épaisseur du contour",
        "0 = pas de contour",
    ),
    set(
        "border-fill",
        Kind::Ink,
        "text 10%",
        "Couleur du contour",
        "Visible seulement avec border",
    ),
    set(
        "shadow",
        number(0, 40, PX),
        "0",
        "Ombre",
        "Taille de l’ombre",
    ),
    set(
        "shadow-fill",
        Kind::Ink,
        "#000000 40%",
        "Couleur de l’ombre",
        "Une couleur vive donne un halo",
    ),
    set(
        "radius",
        number(0, 24, PX),
        "selon shape",
        "Arrondi",
        "0 = carré",
    ),
];

const SCROLL: &[Setting] = &[
    set("fill", Kind::Ink, "text 30%", "Couleur", "Au repos"),
    set(
        "hover",
        Kind::Ink,
        "text 70%",
        "Couleur au survol",
        "Quand tu l’attrapes",
    ),
    set("width", number(2, 12, PX), "6", "Largeur", "En pixels"),
    set("radius", number(0, 6, PX), "0", "Arrondi", "0 = carré"),
];

const LEVER: &[Setting] = &[
    set(
        "fill",
        Kind::Ink,
        "text 40%",
        "Éteint",
        "Fond quand c’est coupé",
    ),
    set(
        "active",
        Kind::Ink,
        "accent",
        "Allumé",
        "Fond quand c’est activé",
    ),
    set(
        "knob",
        Kind::Ink,
        "#ffffff",
        "Bouton",
        "La pastille qui glisse",
    ),
    set("radius", number(0, 12, PX), "12", "Arrondi", "0 = carré"),
];

const BARS: &[Setting] = &[
    set(
        "style",
        Kind::Choice(&[
            ("line", "Une barre pleine"),
            ("blocks", "Des petits blocs"),
            ("dots", "Des points"),
        ]),
        "line",
        "Style",
        "Progression et volume",
    ),
    set(
        "height",
        number(2, 14, PX),
        "4",
        "Hauteur",
        "Épaisseur de la barre",
    ),
    set(
        "radius",
        number(0, 7, PX),
        "2",
        "Arrondi",
        "0 = bouts carrés",
    ),
    set(
        "fill",
        Kind::Inks,
        "text",
        "Partie remplie",
        "Une couleur ou un dégradé",
    ),
    set(
        "hover",
        Kind::Inks,
        "accent",
        "Partie remplie au survol",
        "Sous la souris",
    ),
    set("rail", Kind::Ink, "track", "Partie vide", "Ce qu’il reste"),
    set(
        "knob",
        Kind::Choice(&[
            ("hover", "Sous la souris seulement"),
            ("always", "Toujours"),
            ("never", "Jamais"),
        ]),
        "hover",
        "Bouton",
        "La pastille au bout de la barre",
    ),
    set(
        "knob-size",
        number(8, 22, PX),
        "12",
        "Taille du bouton",
        "En pixels",
    ),
    set(
        "knob-fill",
        Kind::Ink,
        "text",
        "Couleur du bouton",
        "La pastille au bout de la barre",
    ),
];

const VERSES: &[Setting] = &[
    set(
        "font",
        Kind::Font,
        "comme title-font",
        "Police",
        "Seulement pour les paroles",
    ),
    set(
        "size",
        number(18, 64, PX),
        "32",
        "Taille",
        "Taille des paroles",
    ),
    set(
        "weight",
        number(300, 900, ""),
        "700",
        "Épaisseur",
        "400 = fin, 900 = très gras",
    ),
    set(
        "spacing",
        number(4, 40, PX),
        "14",
        "Espace entre les lignes",
        "En pixels",
    ),
    set(
        "align",
        Kind::Choice(&[
            ("left", "À gauche"),
            ("center", "Au milieu"),
            ("right", "À droite"),
        ]),
        "left",
        "Alignement",
        "Où les lignes sont posées",
    ),
    set(
        "fill",
        Kind::Inks,
        "couleur de la pochette",
        "Fond",
        "Remplace la couleur de la pochette",
    ),
    set(
        "active",
        Kind::Ink,
        "blanc",
        "Ligne chantée",
        "La ligne en cours",
    ),
    set(
        "past",
        Kind::Ink,
        "blanc à 70 %",
        "Lignes passées",
        "Déjà chantées",
    ),
    set(
        "coming",
        Kind::Ink,
        "blanc à 50 %",
        "Lignes à venir",
        "Pas encore chantées",
    ),
];

const MOTION: &[Setting] = &[
    set(
        "speed",
        number(0, 300, SHARE),
        "100",
        "Vitesse des animations",
        "0 = aucune animation, 200 = deux fois plus vite",
    ),
    set(
        "lift",
        number(0, 8, PX),
        "0",
        "Cartes qui montent",
        "Les pochettes montent sous la souris",
    ),
];

const ZONES: &[Member] = &[
    member("all", "Toutes", "Commun à toutes les zones", PANE),
    member("top", "Haut", "Barre du haut", PANE),
    member("library", "Bibliothèque", "Bibliothèque", PANE),
    member("page", "Page", "Page au centre", PANE),
    member("side", "Droite", "Panneau de droite", PANE),
    member("player", "Lecture", "Barre de lecture", PANE),
    member("menu", "Menus", "Clic droit et boîtes de dialogue", PANE),
];

const PARTS: &[Member] = &[
    member(
        "all",
        "Tous",
        "Commun aux bulles, filtres, boutons, cartes, raccourcis et champs",
        STYLE,
    ),
    member(
        "bubbles",
        "Bulles",
        "Accueil, recherche, Créer, compte",
        STYLE,
    ),
    member(
        "chips",
        "Filtres",
        "Filtres : Tout, Musique, Podcasts",
        STYLE,
    ),
    member("buttons", "Boutons", "Boutons avec du texte", STYLE),
    member(
        "play",
        "Lecture",
        "Bouton lecture des pages et des cartes",
        STYLE,
    ),
    member(
        "player-play",
        "Lecture, en bas",
        "Bouton lecture de la barre de lecture",
        STYLE,
    ),
    member("cards", "Cartes", "Albums et playlists en grille", STYLE),
    member(
        "tiles",
        "Raccourcis",
        "Raccourcis en haut de l’accueil",
        STYLE,
    ),
    member(
        "rows",
        "Lignes",
        "Lignes de titres et de la bibliothèque",
        STYLE,
    ),
    member("fields", "Champs", "Champs à remplir", STYLE),
    member("covers", "Pochettes", "Pochettes", EDGING),
    member("tips", "Aides", "Bulles d’aide sous la souris", NOTES),
    member("notices", "Messages", "Messages en bas de la page", NOTES),
    member("scrollbars", "Défilement", "Barres de défilement", SCROLL),
    member(
        "switches",
        "Interrupteurs",
        "Interrupteurs des paramètres",
        LEVER,
    ),
];

const fn chapter(
    key: &'static str,
    title: &'static str,
    about: &'static str,
    settings: &'static [Setting],
) -> Chapter {
    Chapter {
        key,
        title,
        about,
        members: &[],
        settings,
    }
}

pub const CHAPTERS: &[Chapter] = &[
    chapter(
        "",
        "Identité",
        "Les réglages écrits directement à la racine du fichier.",
        TOP,
    ),
    chapter(
        "colors",
        "Couleurs",
        "La palette. Ces noms servent partout ailleurs : écrire « accent 40% » dans une zone suit la couleur principale. Une couleur peut aussi venir d’une autre, ou de la pochette avec cover.",
        COLORS,
    ),
    chapter("text", "Textes", "Le caractère des lettres.", LETTERS),
    chapter("shape", "Formes", "Les tailles et les arrondis.", SHAPES),
    chapter("layout", "Disposition", "Où vont les grands blocs.", LAYOUT),
    chapter(
        "backdrop",
        "Décor",
        "Ce qu’on voit derrière tout, entre les panneaux et à travers les zones de verre.",
        BACKDROP,
    ),
    Chapter {
        key: "zones",
        title: "Zones",
        about: "Les grands blocs. Mets les réglages communs dans all, puis seulement les différences dans chaque zone. top et player restent transparents tant que tu ne leur donnes rien.",
        members: ZONES,
        settings: &[],
    },
    Chapter {
        key: "parts",
        title: "Éléments",
        about: "Les petits éléments. all s’applique à presque tous. play, player-play et rows se règlent à part.",
        members: PARTS,
        settings: &[],
    },
    chapter("bars", "Barres", "La progression et le volume.", BARS),
    chapter("lyrics", "Paroles", "La page des paroles.", VERSES),
    chapter("motion", "Animations", "Ce qui bouge.", MOTION),
];
