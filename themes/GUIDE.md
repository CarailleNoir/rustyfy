# Créer un thème Rustyfy

Un thème est un petit fichier texte. Il change les couleurs, les formes, la place des blocs, le décor, les boutons, les barres, les paroles et les animations. Il ne contient jamais de programme : tout ce qui n'est pas dans ce guide est refusé.

## Commencer

1. Ouvre **Thèmes**, puis **Créer un thème**.
2. À gauche, le code. À droite, l'explication du réglage où tu es, avec un curseur ou une palette pour le changer à la souris.
3. Tape un guillemet : la liste des réglages possibles s'ouvre. Entrée pour choisir.
4. Rustyfy change en direct, autour de toi. Rien n'est gardé tant que tu n'enregistres pas.

Tu n'aimes pas le code ? L'onglet **Réglages** montre tout avec des curseurs. Les deux écrivent dans le même fichier, tu peux passer de l'un à l'autre.

Tu préfères ton propre logiciel ? **Ouvrir dans mon logiciel** ouvre le fichier dehors. Enregistre, Rustyfy suit. Avec VS Code, les réglages se complètent aussi.

## Le plus petit thème

```json
{
  "name": "Mon premier",
  "author": "Pseudo",
  "colors": { "accent": "#ff5a36" }
}
```

Tout ce que tu n'écris pas garde l'aspect d'origine. Commence petit, ajoute ensuite.

## Comment s'écrit le fichier

- Un réglage : `"nom": valeur`, séparé du suivant par une virgule.
- Un groupe : des réglages entre accolades `{ }`.
- Une liste : des valeurs entre crochets `[ ]`.
- Les textes et les couleurs sont entre guillemets. Les nombres, `true` et `false` n'en ont pas.
- Une note pour toi : tout ce qui suit `//` est ignoré.
- Une virgule de trop à la fin n'est pas une erreur.

```json
{
  // Les notes restent dans ton fichier
  "name": "Exemple notes",
  "author": "Pseudo",
  "shape": {
    "panels": 20, // des panneaux bien ronds
    "gap": 12,
  },
}
```

## Les couleurs

| Écriture | Résultat |
|---|---|
| `"#ff5a36"` | cette couleur exacte |
| `"accent"` | la couleur principale du thème |
| `"text 12%"` | la couleur du texte, transparente : 12 % de présence |
| `"cover"` | la couleur de la pochette du titre en cours |
| `["#ff5a36", "#5a36ff 40%"]` | un dégradé, de 2 à 5 couleurs |
| `"lighter(accent, 20)"` | une couleur calculée |
| `"$brume"` | une couleur rangée dans une variable |

Les noms utilisables sont ceux du groupe `colors`, et `cover`. Préfère un nom à un code : si tu changes `accent`, tout ce qui l'utilise suit.

Dans `colors`, les couleurs ne peuvent pas être transparentes. Partout ailleurs, oui.

## Les fonctions de couleur

| Fonction | Résultat |
|---|---|
| `"lighter(accent, 20)"` | Plus clair de 20 % |
| `"darker(accent, 20)"` | Plus foncé de 20 % |
| `"mix(panel, accent, 30)"` | La première couleur, mélangée à 30 % de la deuxième |
| `"vivid(accent, 40)"` | Plus vif de 40 % |
| `"soft(accent, 40)"` | Plus gris de 40 % |
| `"spin(accent, 120)"` | Tourne la teinte de 120 degrés. 180 donne la couleur opposée |
| `"readable(accent)"` | Noir ou blanc, celui qui se lit le mieux dessus |

Elles se mettent les unes dans les autres, trois au plus : `"lighter(spin(accent, 180), 10) 40%"`.

Avec elles, une seule couleur peut décider de tout le thème :

```json
{
  "name": "Exemple calculé",
  "author": "Pseudo",
  "colors": {
    "accent": "#ff8a5c",
    "on-accent": "readable(accent)",
    "window": "darker(accent, 93)",
    "panel": "darker(accent, 87)",
    "surface": "darker(accent, 80)",
    "raised": "darker(accent, 72)",
    "menu": "darker(accent, 78)",
    "selected": "darker(accent, 64)",
    "subdued": "mix(text, accent, 35)"
  }
}
```

Remplace `"#ff8a5c"` par `"cover"` : toute l'application prend la couleur de chaque titre. Rustyfy corrige tout seul le texte si une pochette le rend illisible.

## Les variables

Range une valeur dans `vars` et réutilise-la avec `$` devant son nom. Une variable contient une couleur, un dégradé, un nombre ou un texte.

```json
{
  "name": "Exemple variables",
  "author": "Pseudo",
  "vars": {
    "brume": "#9fb8ff",
    "rond": 22,
    "ciel": ["#0b1030", "#26306b"]
  },
  "colors": { "accent": "$brume", "window": "#0b1030", "panel": "#121a3d" },
  "shape": { "panels": "$rond" },
  "backdrop": { "fill": "$ciel" },
  "zones": {
    "all": { "fill": "panel 60%", "border": 1, "border-fill": "$brume 25%" }
  }
}
```

Le nom s'écrit en minuscules, sans espace ni accent. Les tirets sont permis.

## Les trois couches

De l'arrière vers l'avant :

1. **`backdrop`**, le décor : un dégradé, des lumières, des formes, un motif, ou la pochette floutée.
2. **`zones`**, les grands blocs posés dessus : barre du haut, bibliothèque, page, panneau de droite, barre de lecture, menus.
3. **`parts`**, les petits éléments : boutons, filtres, cartes, lignes, pochettes, bulles d'aide.

Dans `zones` et `parts`, **`all`** règle tout d'un coup. Ajoute ensuite seulement les exceptions : ce que tu écris dans `player` gagne toujours sur `all`.

Pour voir le décor à travers une zone, donne un petit pourcentage à son `fill`. Une zone pleine cache tout.

## Pas à pas : un thème complet

On part de rien et on ajoute une couche à la fois. Essaie chaque étape.

### Étape 1, la palette

```json
{
  "name": "Pas à pas 1",
  "author": "Pseudo",
  "colors": {
    "window": "#0d0717",
    "panel": "#170d28",
    "surface": "#22143a",
    "raised": "#2e1c4d",
    "menu": "#22143a",
    "selected": "#3d2666",
    "subdued": "#b9a8d6",
    "track": "#45316b",
    "accent": "#ff7ad9",
    "on-accent": "#2a0620"
  }
}
```

### Étape 2, le décor et le verre

```json
{
  "name": "Pas à pas 2",
  "author": "Pseudo",
  "colors": {
    "window": "#0d0717", "panel": "#170d28", "surface": "#22143a", "raised": "#2e1c4d",
    "menu": "#22143a", "selected": "#3d2666", "subdued": "#b9a8d6", "track": "#45316b",
    "accent": "#ff7ad9", "on-accent": "#2a0620"
  },
  "backdrop": {
    "fill": ["#0d0717", "#1d0f3a"],
    "lights": [
      { "color": "accent 50%", "x": 12, "y": 8, "size": 45 },
      { "color": "#5a7bff 50%", "x": 92, "y": 80, "size": 55 }
    ]
  },
  "zones": { "all": { "fill": "panel 55%", "blur": 24, "shine": 45 } }
}
```

### Étape 3, les formes et les boutons

```json
{
  "name": "Pas à pas 3",
  "author": "Pseudo",
  "colors": {
    "window": "#0d0717", "panel": "#170d28", "surface": "#22143a", "raised": "#2e1c4d",
    "menu": "#22143a", "selected": "#3d2666", "subdued": "#b9a8d6", "track": "#45316b",
    "accent": "#ff7ad9", "on-accent": "#2a0620"
  },
  "backdrop": {
    "fill": ["#0d0717", "#1d0f3a"],
    "lights": [
      { "color": "accent 50%", "x": 12, "y": 8, "size": 45 },
      { "color": "#5a7bff 50%", "x": 92, "y": 80, "size": 55 }
    ]
  },
  "zones": {
    "all": { "fill": "panel 55%", "blur": 24, "shine": 45 },
    "player": { "fill": "panel 70%", "radius": 30, "shadow": 24 }
  },
  "shape": { "panels": 20, "covers": 12, "gap": 12 },
  "layout": { "player-margin": 12, "player-width": 88 },
  "parts": {
    "play": { "fill": ["accent", "#9a7bff"], "angle": 135 },
    "chips": { "active": ["accent", "#9a7bff"], "text-active": "on-accent" },
    "rows": { "hover": "accent 14%" }
  },
  "bars": { "height": 5, "fill": ["accent", "#9a7bff"], "knob": "always" },
  "motion": { "lift": 4 }
}
```

## Recette : le verre liquide

```json
{
  "name": "Recette verre",
  "author": "Pseudo",
  "shape": { "panels": 24, "covers": 10, "gap": 12 },
  "layout": { "player-margin": 12, "player-width": 90 },
  "backdrop": { "source": "cover", "blur": 60, "saturation": 160, "dim": 25 },
  "zones": {
    "all": { "fill": "#ffffff 8%", "blur": 30, "saturation": 160, "refraction": 60, "shine": 70 },
    "player": { "fill": "#ffffff 12%", "radius": 44, "shadow": 30 }
  },
  "parts": { "all": { "fill": "#ffffff 10%", "shine": 40 } }
}
```

- `blur` floute ce qui est derrière, `refraction` le déforme sur les bords.
- `shine` ajoute le reflet du contour.

## Recette : une nuit étoilée

```json
{
  "name": "Recette nuit",
  "author": "Pseudo",
  "colors": { "window": "#05060f", "panel": "#0d1226", "accent": "#ffe08a" },
  "backdrop": {
    "fill": ["#05060f", "#1a2150"],
    "pattern": "stars",
    "pattern-fill": "#ffffff 60%",
    "pattern-size": 46,
    "shapes": [
      { "shape": "moon", "color": "#fff3d0 90%", "x": 88, "y": 14, "size": 4, "angle": 30 },
      { "shape": "circle", "color": "#fff3d0 12%", "x": 88, "y": 14, "size": 9, "blur": 60 }
    ]
  },
  "zones": { "all": { "fill": "panel 62%", "blur": 6 } }
}
```

`x` et `y` placent la forme en % de la fenêtre. `size` est son rayon, en % de la largeur.

## Recette : un cahier, tout carré

```json
{
  "name": "Recette cahier",
  "author": "Pseudo",
  "colors": {
    "window": "#f3ecdc", "panel": "#fbf7ec", "surface": "#ece3cf", "raised": "#e2d7be",
    "menu": "#fbf7ec", "selected": "#d9ccae", "text": "#2b2620", "subdued": "#6b6152",
    "track": "#cfc3a8", "accent": "#b3402e", "on-accent": "#ffffff"
  },
  "font": "Georgia",
  "shape": { "panels": 0, "covers": 0, "buttons": 0 },
  "backdrop": { "pattern": "grid", "pattern-fill": "#4a7ab0 16%", "pattern-size": 26 },
  "zones": { "all": { "border": 1, "border-fill": "text 30%" } },
  "parts": {
    "chips": { "fill": "text 0%", "border": 1, "border-fill": "text 50%" },
    "covers": { "border": 1, "border-fill": "text 40%" }
  },
  "bars": { "height": 3, "radius": 0, "knob": "never" }
}
```

## Recette : des vinyles et des paroles au milieu

```json
{
  "name": "Recette vinyle",
  "author": "Pseudo",
  "colors": { "window": "#120c08", "panel": "#1d140d", "accent": "#f0a04b", "on-accent": "#1d140d" },
  "text": { "title-case": "upper", "title-spacing": 2 },
  "shape": { "cover-style": "disc" },
  "layout": { "header": "center", "player-order": "controls-first", "player-progress": "edge" },
  "lyrics": {
    "align": "center",
    "size": 38,
    "fill": ["#1d140d", "#3a2412"],
    "active": "accent",
    "past": "text 45%",
    "coming": "text 30%"
  },
  "parts": { "covers": { "shadow": 16 } }
}
```

## L'éditeur

| Touche | Effet |
|---|---|
| Entrée ou Tab | prendre la proposition choisie |
| Ctrl + Espace | ouvrir les propositions |
| Ctrl + Z, Ctrl + Y | annuler, refaire |
| Ctrl + S | enregistrer le thème |
| Ctrl + D | copier la ligne en dessous |
| Ctrl + / | mettre la ligne en note, ou l'enlever |
| Alt + flèches | déplacer la ligne |
| Ctrl + Maj + F | ranger le fichier proprement |
| Tab, Maj + Tab | avancer ou reculer les lignes |

- Tu peux chercher un réglage par son nom ou en français : `flou`, `arrondi`, `ombre`, `titre`.
- Un carré de couleur à gauche de la ligne montre la couleur écrite.
- Les erreurs sont listées en bas. Clique pour y aller. **Corriger** la répare quand Rustyfy connaît la réponse.
- Tant qu'il reste une erreur, le dernier aspect valable reste affiché.
- Le bouton **Ajouter** pose des blocs tout prêts : décors, verre, néon, dégradés.

## Rester lisible

- Dans une zone de verre, Rustyfy assombrit ou éclaircit le fond tout seul si le texte devient illisible.
- Pour le reste, l'éditeur prévient quand un texte ne ressort pas assez. Un thème illisible ne peut pas être publié.
- Un motif discret fatigue moins : 5 à 15 % suffisent pour `pattern-fill`.
- Teste avec plusieurs titres si ton thème utilise `cover`.

## Partager et publier

1. **Copier** met le thème dans le presse-papiers. Ton ami fait **Coller** dans son éditeur.
2. **Publier** ouvre GitHub dans Rustyfy avec ton fichier déjà rempli. Connecte-toi et valide la proposition.
3. Un contrôle automatique lit le fichier. Une fois accepté, ton thème apparaît chez tout le monde dans **Communauté**, avec tes notes et tes variables.

Il faut un nom, un auteur, et aucun thème déjà publié sous le même nom.

À la main : ajoute `themes/community/<nom>.json`, puis vérifie avec `cargo run -p rustyfy-theme -- check themes`.

## Quand ça ne marche pas

| Problème | Réponse |
|---|---|
| Je ne vois pas mon décor | Les zones sont pleines. Donne un petit % à `zones.all.fill` |
| Mon contour n'apparaît pas | Dans une zone, il faut `border` en plus de `border-fill` |
| Ma police ne change rien | Elle doit être installée sur le PC, et son nom écrit comme dans Windows |
| `blur` du décor ne fait rien | Il floute la pochette : il faut `"source": "cover"` |
| Mon image de fond cache le décor | L'image choisie dans Thèmes passe avant le décor. Enlève-la |
| `play` ne suit pas `all` | C'est voulu : `play`, `player-play` et `rows` se règlent à part |

Limites : 48 Ko par fichier, 8 lumières, 16 formes, 5 couleurs par dégradé.

## Tous les réglages

### Identité

Les réglages écrits directement à la racine du fichier.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `name` | texte, 32 lettres au plus | obligatoire | **Nom**. Le nom du thème, le seul réglage obligatoire |
| `author` | texte, 32 lettres au plus | vide | **Auteur**. Ton pseudo, obligatoire pour publier |
| `description` | texte, 100 lettres au plus | vide | **Description**. Le thème en une phrase |
| `font` | nom d’une police | celle de Spotify | **Police**. Police de tous les textes. Elle doit être installée sur le PC, sinon celle de Spotify est gardée |

### Couleurs : `colors`

La palette. Ces noms servent partout ailleurs : écrire « accent 40% » dans une zone suit la couleur principale. Une couleur peut aussi venir d’une autre, ou de la pochette avec cover.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `accent` | couleur, sans transparence | #1ed760 | **Couleur principale**. Bouton lecture, titre en cours, éléments actifs |
| `on-accent` | couleur, sans transparence | #000000 | **Icône sur la principale**. Le triangle posé dans le bouton lecture |
| `window` | couleur, sans transparence | #000000 | **Fenêtre**. Tout au fond, derrière les panneaux |
| `panel` | couleur, sans transparence | #121212 | **Panneaux**. Bibliothèque, page et côté droit |
| `text` | couleur, sans transparence | #ffffff | **Texte**. Titres et boutons |
| `subdued` | couleur, sans transparence | #b3b3b3 | **Texte secondaire**. Artistes, durées, détails |
| `surface` | couleur, sans transparence | #1f1f1f | **Surfaces**. Recherche et boutons ronds |
| `raised` | couleur, sans transparence | #2a2a2a | **Surfaces au survol**. Quand la souris passe dessus |
| `menu` | couleur, sans transparence | #282828 | **Menus**. Clic droit et boîtes de dialogue |
| `selected` | couleur, sans transparence | #474747 | **Sélection**. La playlist ouverte, sous la souris |
| `track` | couleur, sans transparence | #4d4d4d | **Barres vides**. Partie vide du volume et de la progression |

### Textes : `text`

Le caractère des lettres.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `title-font` | nom d’une police | comme font | **Police des titres**. Police des grands titres seulement |
| `title-weight` | 400 à 900 | 700 | **Épaisseur des titres**. 400 = fin, 700 = gras, 900 = très gras |
| `title-case` | un de ces mots | normal | **Majuscules des titres**. Change l’écriture des grands titres.<br>`normal` : Comme écrit<br>`upper` : TOUT EN MAJUSCULES<br>`lower` : tout en minuscules |
| `title-spacing` | 0 à 12 px | 0 | **Espace entre les lettres**. Écarte les lettres des grands titres |
| `title-italic` | true ou false | false | **Titres en italique**. Penche les grands titres |
| `weight` | 300 à 700 | 400 | **Épaisseur des textes**. Pour tous les textes simples |
| `size` | 85 à 115 % | 100 | **Taille des textes**. Agrandit ou réduit tous les textes |

### Formes : `shape`

Les tailles et les arrondis.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `panels` | 0 à 40 px | 8 | **Arrondi des panneaux**. 0 = carré |
| `covers` | 0 à 40 px | 4 | **Arrondi des pochettes**. 0 = carré |
| `cover-style` | un de ces mots | square | **Forme des pochettes**. Change toutes les pochettes de l’application.<br>`square` : Carrée, avec l’arrondi de covers<br>`circle` : Ronde<br>`disc` : Comme un disque vinyle, avec un trou au milieu |
| `buttons` | 0 à 24 px | 16 | **Arrondi des boutons**. 0 = carré, 16 et plus = rond |
| `gap` | 0 à 32 px | 8 | **Espace entre les panneaux**. 0 = collés |
| `rows` | 48 à 72 px | 56 | **Hauteur des lignes**. Lignes de titres et de la bibliothèque |
| `cards` | 120 à 200 px | 154 | **Taille des pochettes**. Albums et playlists en grille |
| `icons` | 80 à 130 % | 100 | **Taille des icônes**. Agrandit ou réduit toutes les icônes |

### Disposition : `layout`

Où vont les grands blocs.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `library` | un de ces mots | left | **Côté de la bibliothèque**. Le panneau de droite passe de l’autre côté.<br>`left` : À gauche<br>`right` : À droite |
| `library-width` | 260 à 460 px | automatique | **Largeur de la bibliothèque**. Sans ce réglage, elle suit la taille de la fenêtre |
| `side-width` | 280 à 460 px | automatique | **Largeur du panneau de droite**. Sans ce réglage, elle suit la taille de la fenêtre |
| `player` | un de ces mots | bottom | **Place de la barre de lecture**. En bas ou en haut de la fenêtre.<br>`bottom` : En bas<br>`top` : En haut, sous la recherche |
| `player-height` | 72 à 120 px | 88 | **Hauteur de la barre de lecture**. Plus haute = pochette plus grande |
| `player-width` | 50 à 100 % | 100 | **Largeur de la barre de lecture**. En % de la fenêtre |
| `player-margin` | 0 à 40 px | 0 | **Barre de lecture détachée**. Elle flotte au-dessus du bord |
| `player-order` | un de ces mots | classic | **Ordre de la barre de lecture**. Change les blocs de place.<br>`classic` : Titre, boutons, volume<br>`controls-first` : Boutons à gauche, titre au milieu<br>`mirror` : Volume, boutons, titre |
| `player-progress` | un de ces mots | inside | **Place de la progression**. Où se trouve la barre du temps.<br>`inside` : Sous les boutons, avec les durées<br>`edge` : Un trait sur tout le bord de la barre |
| `page-margin` | 16 à 80 px | 40 | **Marge des pages**. Espace sur les côtés de l’accueil et des pages |
| `header` | un de ces mots | side | **Haut des playlists**. Comment la pochette et le titre sont posés.<br>`side` : Pochette à gauche, titre à côté<br>`center` : Pochette au milieu, titre dessous |
| `gradients` | true ou false | true | **Dégradés**. Le haut des pages prend la couleur de la pochette |
| `captions` | un de ces mots | windows | **Boutons de la fenêtre**. Réduire, agrandir, fermer.<br>`windows` : Comme Windows<br>`dots` : Trois pastilles de couleur |
| `hide` | une liste de ces mots | rien | **Éléments cachés**. Enlève ce que tu ne veux pas voir.<br>`shortcuts` : Les raccourcis en haut de l’accueil<br>`numbers` : Les numéros devant les titres<br>`album` : La colonne album<br>`explicit` : Le petit E des titres explicites<br>`artist` : La fiche de l’artiste à droite |

### Décor : `backdrop`

Ce qu’on voit derrière tout, entre les panneaux et à travers les zones de verre.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `source` | un de ces mots | colors | **Fond**. Ce qui est peint en premier.<br>`colors` : Les couleurs, lumières, formes et motif choisis plus bas<br>`cover` : La pochette du titre en cours, floutée, qui change à chaque titre |
| `fill` | couleur ou dégradé | window | **Couleurs**. Une couleur, ou un dégradé de 2 à 5 couleurs |
| `gradient` | un de ces mots | linear | **Type de dégradé**. Comment les couleurs de fill se suivent.<br>`linear` : En ligne droite<br>`radial` : En rond, depuis le milieu<br>`conic` : En éventail, autour du milieu |
| `angle` | 0 à 360 degrés | 180 | **Direction du dégradé**. 180 = de haut en bas, 90 = vers la droite |
| `lights` | liste, 8 au plus | aucune | **Lumières**. Des taches de lumière douces posées sur le fond |
| `shapes` | liste, 16 au plus | aucune | **Formes**. Des dessins posés sur le fond : ronds, étoiles, lunes… |
| `pattern` | un de ces mots | none | **Motif**. Un dessin répété sur tout le fond.<br>`none` : Aucun<br>`dots` : Des points<br>`grid` : Un quadrillage<br>`lines` : Des lignes<br>`waves` : Des vagues<br>`zigzag` : Des zigzags<br>`checker` : Un damier<br>`crosses` : Des petites croix<br>`rings` : Des cercles<br>`hexagons` : Des alvéoles<br>`triangles` : Des triangles<br>`bricks` : Des briques<br>`stars` : Un ciel étoilé |
| `pattern-fill` | couleur | text 8% | **Couleur du motif**. Reste discret : 5 à 15 % suffisent souvent |
| `pattern-size` | 6 à 160 px | 24 | **Taille du motif**. Distance entre deux dessins |
| `pattern-width` | 1 à 24 px | 1 | **Épaisseur du motif**. Largeur des traits ou des points |
| `pattern-angle` | 0 à 360 degrés | 0 | **Rotation du motif**. 45 pour des diagonales |
| `vignette` | 0 à 100 % | 0 | **Bords assombris**. Fonce les coins de la fenêtre |
| `dim` | 0 à 100 % | 0 | **Voile**. Couche de la couleur window par-dessus le fond |
| `grain` | 0 à 100 % | 0 | **Grain**. Grain de pellicule photo |
| `blur` | 0 à 100 px | 60 | **Flou de la pochette**. Seulement avec source : cover |
| `saturation` | 0 à 250 % | 100 | **Couleurs de la pochette**. 0 = gris, 200 = très vives. Seulement avec source : cover |

Chaque lumière de `lights` :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `color` | couleur | obligatoire | **Couleur**. Couleur de la lumière, avec un % pour la doser |
| `x` | 0 à 100 % | obligatoire | **Position horizontale**. 0 = tout à gauche, 100 = tout à droite |
| `y` | 0 à 100 % | obligatoire | **Position verticale**. 0 = tout en haut, 100 = tout en bas |
| `size` | 5 à 150 % | obligatoire | **Taille**. Rayon, en % de la largeur de la fenêtre |

Chaque forme de `shapes` :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `shape` | un de ces mots | obligatoire | **Forme**. Ce qui est dessiné.<br>`circle` : Un rond plein<br>`ring` : Un cercle vide<br>`square` : Un carré plein<br>`frame` : Un carré vide<br>`triangle` : Un triangle<br>`hexagon` : Un hexagone<br>`star` : Une étoile à cinq branches<br>`heart` : Un cœur<br>`line` : Un trait<br>`moon` : Un croissant de lune |
| `color` | couleur | obligatoire | **Couleur**. Couleur de la forme, avec un % pour la doser |
| `x` | 0 à 100 % | obligatoire | **Position horizontale**. 0 = tout à gauche, 100 = tout à droite |
| `y` | 0 à 100 % | obligatoire | **Position verticale**. 0 = tout en haut, 100 = tout en bas |
| `size` | 1 à 150 % | obligatoire | **Taille**. Rayon, en % de la largeur de la fenêtre |
| `angle` | 0 à 360 degrés | 0 | **Rotation**. Tourne la forme sur elle-même |
| `width` | 1 à 80 px | 3 | **Épaisseur du trait**. Seulement pour ring, frame et line |
| `blur` | 0 à 100 px | 0 | **Flou**. Rend les bords doux |

### Zones : `zones`

Les grands blocs. Mets les réglages communs dans all, puis seulement les différences dans chaque zone. top et player restent transparents tant que tu ne leur donnes rien.

| Nom | Ce que c'est |
|---|---|
| `all` | Commun à toutes les zones |
| `top` | Barre du haut |
| `library` | Bibliothèque |
| `page` | Page au centre |
| `side` | Panneau de droite |
| `player` | Barre de lecture |
| `menu` | Clic droit et boîtes de dialogue |

Réglages possibles :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `fill` | couleur ou dégradé | panel | **Teinte**. Posée sur le verre. Avec un petit %, on voit à travers |
| `angle` | 0 à 360 degrés | 180 | **Direction du dégradé**. 180 = de haut en bas, 90 = vers la droite |
| `blur` | 0 à 80 px | 0 | **Flou du verre**. Floute ce qu’il y a derrière |
| `saturation` | 0 à 250 % | 100 | **Couleurs derrière le verre**. 180 = effet Apple |
| `refraction` | 0 à 100 % | 0 | **Effet loupe**. Déforme le fond sur les bords |
| `shine` | 0 à 100 % | 0 | **Reflet**. Lumière sur le contour |
| `border` | 0 à 4 px | 0 | **Épaisseur du contour**. 0 = pas de contour |
| `border-fill` | couleur | text 15% | **Couleur du contour**. Visible seulement avec border |
| `shadow` | 0 à 60 px | 0 | **Ombre**. Taille de l’ombre autour |
| `shadow-fill` | couleur | #000000 40% | **Couleur de l’ombre**. Une couleur vive donne un halo |
| `radius` | 0 à 44 px | shape.panels | **Arrondi**. Seulement pour cette zone |
| `text` | couleur | text | **Texte**. Couleur des textes, seulement dans cette zone |
| `subdued` | couleur | subdued | **Texte secondaire**. Seulement dans cette zone |
| `accent` | couleur | accent | **Couleur principale**. Seulement dans cette zone |


### Éléments : `parts`

Les petits éléments. all s’applique à presque tous. play, player-play et rows se règlent à part.

| Nom | Ce que c'est |
|---|---|
| `all` | Commun aux bulles, filtres, boutons, cartes, raccourcis et champs |
| `bubbles` | Accueil, recherche, Créer, compte |
| `chips` | Filtres : Tout, Musique, Podcasts |
| `buttons` | Boutons avec du texte |
| `play` | Bouton lecture des pages et des cartes |
| `player-play` | Bouton lecture de la barre de lecture |
| `cards` | Albums et playlists en grille |
| `tiles` | Raccourcis en haut de l’accueil |
| `rows` | Lignes de titres et de la bibliothèque |
| `fields` | Champs à remplir |

Réglages possibles :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `fill` | couleur ou dégradé | selon l’élément | **Fond**. Au repos |
| `hover` | couleur ou dégradé | fill, un peu plus fort | **Fond au survol**. Sous la souris |
| `active` | couleur ou dégradé | selon l’élément | **Fond choisi**. Quand l’élément est sélectionné |
| `text` | couleur | text | **Texte**. Couleur du texte et des icônes |
| `text-hover` | couleur | comme text | **Texte au survol**. Sous la souris |
| `text-active` | couleur | choisie pour se lire | **Texte choisi**. Quand l’élément est sélectionné |
| `angle` | 0 à 360 degrés | 180 | **Direction du dégradé**. 180 = de haut en bas, 90 = vers la droite |
| `shine` | 0 à 100 % | 0 | **Reflet**. Lumière en haut, avec un contour clair |
| `border` | 0 à 4 px | 0 | **Épaisseur du contour**. 0 = pas de contour |
| `border-fill` | couleur | text 45% | **Couleur du contour**. Visible seulement avec border |
| `shadow` | 0 à 40 px | 0 | **Ombre**. À garder pour des fonds pleins |
| `shadow-fill` | couleur | #000000 30% | **Couleur de l’ombre**. Une couleur vive donne un halo |
| `radius` | 0 à 44 px | selon shape | **Arrondi**. Seulement pour cet élément |

| Nom | Ce que c'est |
|---|---|
| `covers` | Pochettes |

Réglages possibles :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `border` | 0 à 6 px | 0 | **Épaisseur du contour**. 0 = pas de contour |
| `border-fill` | couleur | text 20% | **Couleur du contour**. Visible seulement avec border |
| `shadow` | 0 à 40 px | 0 | **Ombre**. Taille de l’ombre sous les pochettes |
| `shadow-fill` | couleur | #000000 50% | **Couleur de l’ombre**. Une couleur vive donne un halo |

| Nom | Ce que c'est |
|---|---|
| `tips` | Bulles d’aide sous la souris |
| `notices` | Messages en bas de la page |

Réglages possibles :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `fill` | couleur | selon l’élément | **Fond**. Couleur de la bulle |
| `text` | couleur | selon l’élément | **Texte**. Couleur du texte |
| `border` | 0 à 4 px | selon l’élément | **Épaisseur du contour**. 0 = pas de contour |
| `border-fill` | couleur | text 10% | **Couleur du contour**. Visible seulement avec border |
| `shadow` | 0 à 40 px | 0 | **Ombre**. Taille de l’ombre |
| `shadow-fill` | couleur | #000000 40% | **Couleur de l’ombre**. Une couleur vive donne un halo |
| `radius` | 0 à 24 px | selon shape | **Arrondi**. 0 = carré |

| Nom | Ce que c'est |
|---|---|
| `scrollbars` | Barres de défilement |

Réglages possibles :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `fill` | couleur | text 30% | **Couleur**. Au repos |
| `hover` | couleur | text 70% | **Couleur au survol**. Quand tu l’attrapes |
| `width` | 2 à 12 px | 6 | **Largeur**. En pixels |
| `radius` | 0 à 6 px | 0 | **Arrondi**. 0 = carré |

| Nom | Ce que c'est |
|---|---|
| `switches` | Interrupteurs des paramètres |

Réglages possibles :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `fill` | couleur | text 40% | **Éteint**. Fond quand c’est coupé |
| `active` | couleur | accent | **Allumé**. Fond quand c’est activé |
| `knob` | couleur | #ffffff | **Bouton**. La pastille qui glisse |
| `radius` | 0 à 12 px | 12 | **Arrondi**. 0 = carré |


### Barres : `bars`

La progression et le volume.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `style` | un de ces mots | line | **Style**. Progression et volume.<br>`line` : Une barre pleine<br>`blocks` : Des petits blocs<br>`dots` : Des points |
| `height` | 2 à 14 px | 4 | **Hauteur**. Épaisseur de la barre |
| `radius` | 0 à 7 px | 2 | **Arrondi**. 0 = bouts carrés |
| `fill` | couleur ou dégradé | text | **Partie remplie**. Une couleur ou un dégradé |
| `hover` | couleur ou dégradé | accent | **Partie remplie au survol**. Sous la souris |
| `rail` | couleur | track | **Partie vide**. Ce qu’il reste |
| `knob` | un de ces mots | hover | **Bouton**. La pastille au bout de la barre.<br>`hover` : Sous la souris seulement<br>`always` : Toujours<br>`never` : Jamais |
| `knob-size` | 8 à 22 px | 12 | **Taille du bouton**. En pixels |
| `knob-fill` | couleur | text | **Couleur du bouton**. La pastille au bout de la barre |

### Paroles : `lyrics`

La page des paroles.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `font` | nom d’une police | comme title-font | **Police**. Seulement pour les paroles |
| `size` | 18 à 64 px | 32 | **Taille**. Taille des paroles |
| `weight` | 300 à 900 | 700 | **Épaisseur**. 400 = fin, 900 = très gras |
| `spacing` | 4 à 40 px | 14 | **Espace entre les lignes**. En pixels |
| `align` | un de ces mots | left | **Alignement**. Où les lignes sont posées.<br>`left` : À gauche<br>`center` : Au milieu<br>`right` : À droite |
| `fill` | couleur ou dégradé | couleur de la pochette | **Fond**. Remplace la couleur de la pochette |
| `active` | couleur | blanc | **Ligne chantée**. La ligne en cours |
| `past` | couleur | blanc à 70 % | **Lignes passées**. Déjà chantées |
| `coming` | couleur | blanc à 50 % | **Lignes à venir**. Pas encore chantées |

### Animations : `motion`

Ce qui bouge.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `speed` | 0 à 300 % | 100 | **Vitesse des animations**. 0 = aucune animation, 200 = deux fois plus vite |
| `lift` | 0 à 8 px | 0 | **Cartes qui montent**. Les pochettes montent sous la souris |
