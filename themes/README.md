# Thèmes

Le guide complet, avec tous les réglages : **[GUIDE.md](GUIDE.md)**.

## Partager le tien

1. Dans Rustyfy : **Thèmes → Créer un thème**, puis **Publier**.
2. Ou à la main : ajoute `themes/community/<nom>.json` et ouvre une pull request.

La vérification est automatique. Un thème ne contient jamais de code : seuls les réglages du guide sont acceptés, et les textes doivent rester lisibles.

Pour vérifier chez toi :

```
cargo run -p rustyfy-theme -- check themes/community/<nom>.json
```
