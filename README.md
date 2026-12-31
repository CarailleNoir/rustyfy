# Rustyfy

L'interface de Spotify refaite en Rust : la même chose, en plus léger. Environ 170 Mo de RAM, avec un compte gratuit.

## Installer

Télécharge ton fichier dans les [Releases](../../releases), ouvre Rustyfy, connecte-toi.

Au premier lancement, Rustyfy récupère le lecteur officiel chez Spotify (170 Mo). Spotify n'a pas besoin d'être installé, et les publicités du compte gratuit restent là.

| Système | État |
| --- | --- |
| Windows 11 | Fonctionne |
| macOS | Écrit, pas encore testé |
| Linux | Interface seulement, pas encore de musique ni de test |

## Thèmes

Couleurs, formes et disposition se changent dans l'application. Les thèmes de la communauté arrivent par une [pull request](themes/README.md), contrôlée automatiquement.

## Compiler

```
cargo build --release
```

Pour publier une version, pousse un tag `v*` : GitHub compile et publie tout.

---

Projet indépendant, sans lien avec Spotify AB. Interface faite avec [Slint](https://slint.dev), icônes [Phosphor](https://phosphoricons.com).
