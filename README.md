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

## En plus de Spotify

- **Thèmes** : quatre-vingts fournis, un éditeur dans l'application, un [guide](themes/GUIDE.md) pour créer le tien et le [partager](themes/README.md)
- **Ctrl + K** : tout trouver et tout lancer au clavier
- Mini-lecteur, plein écran avec paroles, minuterie d'arrêt
- Tri, recherche et déplacement des titres à la souris, doublons repérés
- Titres et artistes bloqués, bilan de tes écoutes gardé sur ton PC
- Présence Discord

## Compiler

```
cargo build --release
```

Pour publier une version, pousse un tag `v*` : GitHub compile et publie tout.

## Licence

© 2026 CarailleNoir, [GPL-3.0](LICENSE). Tu peux faire un fork et le partager, à condition de garder ce crédit, d'indiquer tes changements et de publier ton code sous la même licence.

---

Projet indépendant, sans lien avec Spotify AB. Interface faite avec [Slint](https://slint.dev), icônes [Phosphor](https://phosphoricons.com).
