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

<!-- reference -->
