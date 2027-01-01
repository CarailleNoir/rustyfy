# Rustyfy

Spotify, refait en Rust. Même interface, tes vraies playlists, et environ 180 Mo de RAM au lieu de 500. Ça marche avec un compte gratuit.

![La page d'accueil avec le thème Liquid Glass](docs/accueil.webp)

## Installation

Télécharge `rustyfy-windows-x64.exe` dans les [Releases](../../releases), lance-le et connecte-toi. Pas besoin d'avoir Spotify sur le PC : au premier lancement, Rustyfy télécharge le lecteur officiel (170 Mo) et le garde caché derrière.

C'est donc toujours Spotify qui joue la musique. Les pubs du compte gratuit restent, et rien n'est débloqué.

Rustyfy est fait pour Windows 11. La version macOS existe mais personne ne l'a encore essayée, et sous Linux il n'y a que l'interface, sans le son.

## Ce qu'il y a en plus

- 81 thèmes, et un éditeur pour faire le tien
- les paroles en plein écran, et un mini-lecteur
- `Ctrl + K` pour trouver n'importe quoi
- bloquer un titre ou un artiste
- trier une playlist, y chercher un titre, repérer les doublons
- une minuterie pour s'endormir en musique
- tes statistiques d'écoute, qui restent sur ton PC
- ce que tu écoutes affiché sur Discord

| | |
| --- | --- |
| ![Thème Néon](docs/neon.webp) | ![Thème Club de jazz](docs/jazz.webp) |
| ![Thème Manga](docs/manga.webp) | ![La page de profil](docs/profil.webp) |
| ![Le plein écran](docs/plein-ecran.webp) | ![La page des thèmes](docs/themes.webp) |

## Faire un thème

Un thème est un simple fichier JSON. Le [guide](themes/GUIDE.md) explique tout, et tu peux [proposer le tien](themes/README.md) pour qu'il apparaisse dans l'application.

## Compiler soi-même

Il faut [Rust](https://rustup.rs), puis :

```
cargo build --release
```

## Licence

[GPL-3.0](LICENSE). Les forks sont les bienvenus : garde le nom de l'auteur, CarailleNoir, et publie ton code sous la même licence.

Rustyfy n'est pas affilié à Spotify. L'interface utilise [Slint](https://slint.dev) et les icônes [Phosphor](https://phosphoricons.com).
