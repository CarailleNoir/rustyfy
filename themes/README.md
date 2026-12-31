# Thèmes

Le plus simple : dans Rustyfy, **Thèmes → Créer un thème**, puis **Publier**.

À la main : ajoute `themes/community/<nom>.json`. Tout est facultatif sauf `name` et `author`.

```json
{
  "name": "Mon thème",
  "author": "Pseudo",
  "description": "En une phrase",
  "colors": {
    "window": "#000000", "panel": "#121212", "surface": "#1f1f1f",
    "raised": "#2a2a2a", "menu": "#282828", "selected": "#474747",
    "text": "#ffffff", "subdued": "#b3b3b3", "track": "#4d4d4d",
    "accent": "#1ed760", "on-accent": "#000000"
  },
  "shape": { "panels": 8, "covers": 4, "buttons": 16, "gap": 8, "rows": 56, "cards": 154 },
  "layout": { "library": "left", "player": "bottom", "gradients": true },
  "font": ""
}
```

Un thème ne contient que des couleurs, des tailles et du texte court. Tout le reste est refusé, donc il ne peut pas contenir de code.

Vérifier avant d'envoyer : `cargo run -p rustyfy-theme -- check themes`
