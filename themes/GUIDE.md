# Créer un thème Rustyfy

Un thème est un fichier texte `.json`. Il change les couleurs, les formes, la disposition, le décor, les zones de verre et chaque type de bouton. Il ne contient jamais de code : tout ce qui n'est pas dans ce guide est refusé.

## Commencer en 1 minute

1. Dans Rustyfy : **Thèmes → Créer un thème → Ouvrir dans mon éditeur**.
2. Change une valeur, enregistre : Rustyfy se met à jour tout de suite.
3. Une erreur ? Rustyfy t'écrit la ligne et ce qu'il faut corriger. L'ancien aspect reste affiché en attendant.

Avec VS Code, les réglages se complètent tout seuls et leur explication s'affiche sous la souris.

Tu préfères la souris ? La même page a des curseurs et des palettes, et les deux façons se mélangent.

## Le plus petit thème

```json
{
  "name": "Mon premier",
  "author": "Pseudo",
  "colors": { "accent": "#ff5a36" }
}
```

Tout ce que tu n'écris pas garde l'aspect d'origine.

## Les couleurs

Dans `colors`, une couleur s'écrit `#rrvvbb`. Partout ailleurs, tu as le choix :

| Écriture | Résultat |
|---|---|
| `"#ff5a36"` | cette couleur |
| `"accent"` | la couleur principale du thème |
| `"text 12%"` | la couleur du texte, transparente à 12 % |
| `"cover"` | la couleur de la pochette du titre en cours |
| `["#ff5a36", "#5a36ff 40%"]` | un dégradé (5 couleurs au plus) |

Utilise les noms plutôt que les codes : si tu changes `accent`, tout suit.

## Comment c'est construit

Trois couches, de l'arrière vers l'avant :

1. **`backdrop`**, le décor : un dégradé, des lumières, ou la pochette floutée.
2. **`zones`**, les grands blocs posés dessus : du verre plus ou moins transparent.
3. **`parts`**, les petits éléments : boutons, cartes, lignes.

Dans `zones` et `parts`, **`all`** règle tout d'un coup. Ajoute ensuite seulement les exceptions.

## Exemple : le verre

```json
{
  "name": "Exemple verre",
  "author": "Pseudo",
  "shape": { "panels": 24, "covers": 10, "gap": 12 },
  "layout": { "player-margin": 12, "player-width": 90 },
  "backdrop": { "source": "cover", "blur": 60, "saturation": 160, "dim": 25 },
  "zones": {
    "all": { "fill": "#ffffff 8%", "blur": 30, "saturation": 160, "refraction": 60, "shine": 70 },
    "player": { "fill": "#ffffff 12%", "radius": 44, "shadow": 30 }
  },
  "parts": {
    "all": { "fill": "#ffffff 10%", "shine": 40 }
  }
}
```

- `fill` avec un petit pourcentage : on voit à travers.
- `blur` floute ce qui est derrière, `refraction` le déforme sur les bords.
- `shine` ajoute le reflet du contour.

## Exemple : des lumières

```json
{
  "name": "Exemple aurore",
  "author": "Pseudo",
  "colors": { "window": "#070b1a", "panel": "#0c1226", "accent": "#5ef2c2" },
  "backdrop": {
    "fill": ["#070b1a", "#0d1a33"],
    "lights": [
      { "color": "#5ef2c2 60%", "x": 15, "y": 10, "size": 50 },
      { "color": "#7a5cff 60%", "x": 85, "y": 30, "size": 60 }
    ]
  },
  "zones": { "all": { "fill": "panel 55%", "blur": 20 } }
}
```

## Exemple : des boutons carrés et des contours

```json
{
  "name": "Exemple carré",
  "author": "Pseudo",
  "shape": { "panels": 0, "covers": 0, "buttons": 0 },
  "zones": { "all": { "border": 1, "border-fill": "accent 60%" } },
  "parts": {
    "chips": { "fill": "accent 12%", "active": "accent", "border": 1, "border-fill": "accent" },
    "cards": { "hover": "accent 18%" }
  }
}
```

## Rester lisible

- Dans les zones de verre, Rustyfy assombrit ou éclaircit le fond tout seul si le texte devient illisible.
- Pour le reste, l'éditeur affiche un avertissement si un texte ne ressort pas assez. Un thème illisible ne peut pas être publié.

## Publier

1. **Thèmes → Créer un thème → Publier**. GitHub s'ouvre dans Rustyfy avec ton fichier déjà rempli.
2. Connecte-toi et valide la proposition.
3. Un contrôle automatique lit le fichier. Une fois accepté, ton thème apparaît chez tout le monde dans **Communauté**.

À la main : ajoute `themes/community/<nom>.json`, puis vérifie avec `cargo run -p rustyfy-theme -- check themes`.

## Tous les réglages

### Identité

Le seul réglage obligatoire est name. author l’est aussi pour publier.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `name` | texte, 32 lettres au plus | obligatoire | Nom du thème |
| `author` | texte, 32 lettres au plus | vide | Ton pseudo |
| `description` | texte, 100 lettres au plus | vide | Le thème en une phrase |
| `font` | texte, 48 lettres au plus | celle de Spotify | Police de tous les textes, elle doit être installée sur le PC |

### Couleurs : `colors`

La palette. Ces noms servent aussi partout ailleurs : écrire accent 40% dans une zone suit la couleur principale.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `window` | #rrvvbb | #000000 | Tout au fond, derrière les panneaux |
| `panel` | #rrvvbb | #121212 | Bibliothèque, page, côté droit |
| `surface` | #rrvvbb | #1f1f1f | Recherche, boutons ronds |
| `raised` | #rrvvbb | #2a2a2a | Surfaces au survol |
| `menu` | #rrvvbb | #282828 | Clic droit et boîtes de dialogue |
| `selected` | #rrvvbb | #474747 | Playlist ouverte, sous la souris |
| `text` | #rrvvbb | #ffffff | Titres et boutons |
| `subdued` | #rrvvbb | #b3b3b3 | Artistes, durées, détails |
| `track` | #rrvvbb | #4d4d4d | Barres de volume et de progression vides |
| `accent` | #rrvvbb | #1ed760 | Bouton lecture, éléments actifs |
| `on-accent` | #rrvvbb | #000000 | Icône posée sur la couleur principale |

### Textes : `text`

Le caractère des lettres.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `title-font` | texte, 48 lettres au plus | comme font | Police des grands titres |
| `title-weight` | 400 à 900 | 700 | Épaisseur des grands titres |
| `weight` | 300 à 700 | 400 | Épaisseur des textes simples |

### Formes : `shape`

Les tailles, en pixels.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `panels` | 0 à 40 | 8 | Arrondi des panneaux |
| `covers` | 0 à 40 | 4 | Arrondi des pochettes |
| `buttons` | 0 à 24 | 16 | Arrondi des boutons : 0 = carré, 16 et plus = rond |
| `gap` | 0 à 32 | 8 | Espace entre les panneaux |
| `rows` | 48 à 72 | 56 | Hauteur des lignes |
| `cards` | 120 à 200 | 154 | Taille des pochettes |

### Disposition : `layout`

Où vont les grands blocs.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `library` | left ou right | left | Côté de la bibliothèque |
| `player` | bottom ou top | bottom | Place de la barre de lecture |
| `player-margin` | 0 à 40 | 0 | Détache la barre de lecture du bord : elle flotte |
| `player-width` | 50 à 100 | 100 | Largeur de la barre de lecture, en % de la fenêtre |
| `gradients` | true ou false | true | Le haut des pages prend la couleur de la pochette |

### Décor : `backdrop`

Ce qu’on voit derrière tout, à travers les zones de verre.

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `source` | colors ou cover | colors | colors = fill et lights, cover = la pochette du titre en cours, floutée, qui change à chaque titre |
| `fill` | couleur ou dégradé | window | Une couleur, ou un dégradé de 2 à 5 couleurs |
| `angle` | 0 à 360 | 180 | Direction du dégradé : 180 = de haut en bas, 90 = vers la droite |
| `lights` | liste | aucune | Jusqu’à 8 taches de lumière douces posées sur le décor |
| `blur` | 0 à 100 | 60 | Flou de la pochette |
| `saturation` | 0 à 250 | 100 | Couleurs de la pochette : 0 = gris, 200 = très vives |
| `dim` | 0 à 100 | 0 | Voile de la couleur window par-dessus le décor |
| `grain` | 0 à 100 | 0 | Grain de pellicule |

Chaque lumière de `lights` :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `color` | couleur | obligatoire | Couleur de la lumière |
| `x` | 0 à 100 | obligatoire | Position : 0 = gauche, 100 = droite |
| `y` | 0 à 100 | obligatoire | Position : 0 = haut, 100 = bas |
| `size` | 5 à 150 | obligatoire | Rayon, en % de la largeur de la fenêtre |

### Zones de verre : `zones`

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

Réglages possibles dans chacun :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `fill` | couleur ou dégradé | panel | Teinte posée sur le verre. Avec un petit %, on voit à travers |
| `angle` | 0 à 360 | 180 | Direction du dégradé de fill |
| `blur` | 0 à 80 | 0 | Flou de ce qu’il y a derrière |
| `saturation` | 0 à 250 | 100 | Couleurs derrière le verre, 180 = effet Apple |
| `refraction` | 0 à 100 | 0 | Déforme le décor sur les bords, comme une loupe |
| `shine` | 0 à 100 | 0 | Reflet de lumière sur le contour |
| `border` | 0 à 4 | 0 | Épaisseur du contour |
| `border-fill` | couleur | text 15% | Couleur du contour |
| `shadow` | 0 à 60 | 0 | Taille de l’ombre autour |
| `shadow-fill` | couleur | #000000 40% | Couleur de l’ombre |
| `radius` | 0 à 44 | shape.panels | Arrondi |

### Éléments : `parts`

Les petits éléments. all s’applique à tous, sauf play et rows qui se règlent à part.

| Nom | Ce que c'est |
|---|---|
| `all` | Commun à tous les éléments |
| `bubbles` | Accueil, recherche, Créer, compte |
| `chips` | Filtres : Tout, Musique, Podcasts |
| `buttons` | Boutons avec du texte |
| `play` | Bouton lecture des pages |
| `cards` | Albums et playlists en grille |
| `tiles` | Raccourcis en haut de l’accueil |
| `rows` | Lignes de titres et de la bibliothèque |
| `fields` | Champs à remplir |

Réglages possibles dans chacun :

| Réglage | Valeur | De base | Effet |
|---|---|---|---|
| `fill` | couleur ou dégradé | selon l’élément | Fond |
| `hover` | couleur ou dégradé | fill un peu plus fort | Fond sous la souris |
| `active` | couleur ou dégradé | selon l’élément | Fond quand il est choisi |
| `angle` | 0 à 360 | 180 | Direction du dégradé |
| `shine` | 0 à 100 | 0 | Reflet en haut, avec un contour clair |
| `border` | 0 à 4 | 0 | Épaisseur du contour |
| `border-fill` | couleur | text 45% | Couleur du contour |
| `shadow` | 0 à 40 | 0 | Taille de l’ombre, pour des fonds pleins |
| `shadow-fill` | couleur | #000000 30% | Couleur de l’ombre |
| `radius` | 0 à 44 | selon shape | Arrondi |
