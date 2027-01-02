# Rustyfy

Spotify, refait en Rust. Même interface, tes vraies playlists, et environ 180 Mo de RAM au lieu de 500. Ça marche avec un compte gratuit.

![La page d'accueil avec le thème Liquid Glass](docs/accueil.webp)

## Installation

Dans les [Releases](../../releases), prends le fichier de ton système :

| | |
| --- | --- |
| Windows 11 | `rustyfy-windows-x64.exe`, à lancer directement |
| macOS | `rustyfy-macos-arm64.zip` (puce Apple) ou `rustyfy-macos-x64.zip` (Intel). La première fois, autorise-le dans Réglages, Confidentialité et sécurité |
| Linux | `rustyfy-linux-x64.tar.gz`, à extraire, puis `./rustyfy` |

Connecte-toi, et c'est prêt. Pas besoin d'avoir Spotify : au premier lancement, Rustyfy télécharge le lecteur officiel (170 Mo) et le garde caché derrière. Sous Linux, il récupère aussi Wine (100 Mo) pour le faire tourner, sans rien toucher à ton système. Il y prend plus de mémoire : environ 600 Mo.

C'est donc toujours Spotify qui joue la musique. Les pubs du compte gratuit restent, et rien n'est débloqué.

## Ce qu'il y a en plus

- 89 thèmes, et un éditeur pour faire le tien
- les paroles en plein écran, et un mini-lecteur
- `Ctrl + K` pour trouver n'importe quoi
- bloquer un titre ou un artiste
- trier une playlist, y chercher un titre, repérer les doublons
- un vrai égaliseur, avec le son corrigé pour ton casque (Windows)
- une minuterie pour s'endormir en musique
- tes statistiques d'écoute, qui restent sur ton PC
- ce que tu écoutes affiché sur Discord

| | |
| --- | --- |
| ![Thème Néon](docs/neon.webp) | ![Thème Club de jazz](docs/jazz.webp) |
| ![Thème Manga](docs/manga.webp) | ![La page de profil](docs/profil.webp) |
| ![Le plein écran](docs/plein-ecran.webp) | ![La page des thèmes](docs/themes.webp) |

## Faire un thème

![L'éditeur de thème](docs/editeur.webp)

L'éditeur est dans l'application : il propose la suite pendant que tu écris, corrige les erreurs et montre le résultat en direct. Tu peux aussi tout faire à la souris, sans toucher au code.

Un thème est un simple fichier JSON, alors ton logiciel habituel marche aussi. Le [guide](themes/GUIDE.md) explique tout, et tu peux [proposer le tien](themes/README.md) pour qu'il apparaisse dans l'application.

## Compiler soi-même

Il faut [Rust](https://rustup.rs), puis :

```
cargo build --release
```

Sous Linux, installe d'abord `libfontconfig1-dev` et `libxkbcommon-dev`.

## Licence

[GPL-3.0](LICENSE). Les forks sont les bienvenus : garde le nom de l'auteur, CarailleNoir, et publie ton code sous la même licence.

Rustyfy n'est pas affilié à Spotify. L'interface utilise [Slint](https://slint.dev) et les icônes [Phosphor](https://phosphoricons.com). Les corrections de casque viennent d'[AutoEq](https://github.com/jaakkopasanen/AutoEq).
