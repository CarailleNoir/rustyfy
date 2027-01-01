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

<!-- recipes -->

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

<!-- reference -->
