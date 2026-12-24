<div align="center">

<img src="docs/logo.png" width="96" alt="">

# Verger

Faire tourner l'app Windows d'Apple Music sous Linux, avec Wine.

[English](README.md) | **Français** | [日本語](README.ja.md)

[![Licence : PolyForm Noncommercial 1.0.0](https://img.shields.io/badge/licence-PolyForm%20Noncommercial%201.0.0-1689C6)](LICENSE)

</div>

> Projet indépendant, sans lien avec Apple ni Microsoft. Le dépôt ne contient le code d'aucun des deux : l'app, c'est vous qui la fournissez, et le script d'installation va chercher le reste aux sources officielles.

## Où en est le projet

On peut se connecter, parcourir sa bibliothèque et ses playlists privées, chercher, écouter la radio et les morceaux, y compris en lossless (ALAC). Les paroles, la file d'attente, les menus du clic droit, le double-clic pour lancer un morceau, les liens vers les artistes et les albums, les flèches des carrousels, le glisser-déposer vers les playlists et la file d'attente, le déplacement dans un morceau, le défilement fluide, le mini-lecteur, les touches multimédia et les contrôles média du bureau (MPRIS, nécessite python-gobject), le volume, les réglages, le redimensionnement et la molette marchent aussi, tout comme les titres en écritures non latines.

Il manque encore les pochettes animées, le retour du mini-lecteur vers la fenêtre principale (cliquez sur la fenêtre principale dans la barre des tâches) et le glisser le long de la barre de progression en partant de la piste (cliquez dessus ou attrapez le curseur : un glisser rapide peut faire planter l'agent audio, il faut alors relancer l'app).

## Installation

### 1. Récupérer l'app

Il vous faut le paquet Microsoft Store d'Apple Music en version **1.1792.39941.0** (identifiant produit `9PFHDD62MXS1`). Sous Windows, le Store le télécharge pour vous. Depuis Linux, un site comme store.rg-adguard.net donne, à partir de cet identifiant, les liens directs vers les serveurs de Microsoft. Prenez le fichier dont le nom ressemble à `AppleInc.AppleMusicWin_1.1792.39941.0_neutral_~_nzyj5cx40ttqa.msixbundle`.

Une autre version démarrera, mais sans les patchs en mémoire : la molette et la fermeture pendant la lecture risquent alors de ne plus marcher.

### 2. Lancer le script

```sh
git clone https://github.com/AnnoyedDev/verger
cd verger
./setup.sh ~/Téléchargements/AppleInc.AppleMusicWin_1.1792.39941.0_neutral_~_nzyj5cx40ttqa.msixbundle
```

Le script fait tout d'un coup, et on peut le relancer sans risque, il saute ce qui est déjà fait. Dans l'ordre, il :

1. installe les outils et bibliothèques avec le gestionnaire de paquets de votre distribution (il demande `sudo`) ;
2. télécharge Wine 11.18 staging-tkg ([Kron4ek](https://github.com/Kron4ek/Wine-Builds), empreinte vérifiée) dans `wine/` ;
3. décompresse l'app dans `app/` ;
4. récupère les trois composants Microsoft présentés dans [`stubs/redist/README.fr.md`](stubs/redist/README.fr.md) ;
5. crée le préfixe Wine, compile les shims et installe WebView2 ;
6. vous indique les [conditions d'Apple](https://www.apple.com/legal/internet-services/itunes/), que l'app vous demande d'accepter au premier lancement (`--accept-eula` enregistre votre accord à sa place).

Comptez environ 2 Go d'espace disque.

### Selon votre distribution

**Arch Linux et dérivées** : rien à préparer. Le script construit le métapaquet `verger` (`packaging/arch/PKGBUILD`), qui ne contient que les dépendances, et l'installe avec `makepkg` et `pacman`. Si le paquet `rust` est installé, acceptez qu'il soit remplacé par `rustup`.

**Debian, Ubuntu et dérivées** : rien à préparer non plus. Le script construit le métapaquet `verger` (`packaging/debian/`) et l'installe avec `apt`. Si votre version n'a pas de paquet `rustup`, il l'installe depuis rustup.rs.

**NixOS** : `setup.sh`, `env.sh` et `apple-music.sh` entrent tout seuls dans l'environnement FHS décrit par `shell.nix`. Il reste à ajouter ceci à `configuration.nix`, puis à lancer `sudo nixos-rebuild switch` :

```nix
boot.kernelModules = [ "ntsync" ];
services.udev.extraRules = ''KERNEL=="ntsync", MODE="0666"'';
services.pipewire = { enable = true; pulse.enable = true; };
hardware.graphics.enable = true;
fonts.packages = with pkgs; [ noto-fonts noto-fonts-cjk-sans ];
```

**Autres distributions** : installez l'équivalent de `rustup`, du compilateur croisé MinGW-w64 pour x86_64 (gcc, binutils, winpthreads), de Python 3 avec fontTools, `unzip`, `7z`, `cabextract`, `curl`, `xz`, `pactl`, des polices Noto et des bibliothèques dont Wine a besoin (freetype, fontconfig, gnutls, chargeur Vulkan, Wayland, xkbcommon, PulseAudio, ALSA, Mesa). Lancez ensuite `./setup.sh --no-deps <msixbundle>`.

## Utilisation

```sh
./apple-music.sh            # lancer
./env.sh wineserver -k      # quitter, ou débloquer après un gel
```

Chaque lancement écrit un log dans `logs/`. Il contient des traces du compte : relisez-le avant de le partager. Pour analyser le son dans Spek, `./record-audio.sh` enregistre ce que joue l'app en FLAC dans `recordings/`.

Pour désinstaller, supprimez le dossier : tout y est, votre session Apple comprise.

## En cas de problème

| Ce qui se passe | Quoi faire |
| --- | --- |
| La fenêtre reste figée | `./env.sh wineserver -k`, puis relancez |
| Pas de son | vérifiez que PipeWire ou PulseAudio tourne (`pactl info`) |
| Des carrés à la place des titres asiatiques | installez les polices Noto CJK |
| `setup.sh` s'arrête sur une erreur d'empreinte | supprimez `.setup-downloads/` et relancez |

Les lignes du genre `err:combase:RoGetActivationFactory Failed to find library` ou `Wayland compositor doesn't support` sont le bruit habituel de Wine.

## Comment ça marche

L'app a besoin de morceaux de WinRT, WinUI 3 et DirectComposition que Wine n'a pas. C'est le rôle de `stubs/amshim`, écrit en Rust. À côté, `stubs/pkgshim.c` corrige les imports que Wine gère mal (la liste est dans `stubs/missing.h`), et `stubs/gen.py` génère des classes WinRT vides pour celles que l'app ouvre sans s'en servir. Les patchs en mémoire visent les DLL de la version 1.1792.39941.0 et vérifient les octets avant d'écrire.

Côté développement, `stubs/build.sh` recompile et réinstalle les shims, `cd stubs/amshim && cargo test --lib --target x86_64-unknown-linux-gnu` lance les tests, et `AMSHIM_TRACE=1` active les traces détaillées.

## Licence

Sous [PolyForm Noncommercial 1.0.0](LICENSE) : vous pouvez l'utiliser, le modifier et le partager, tant que ce n'est pas pour un usage commercial. Apple Music et Apple sont des marques d'Apple Inc. ; Windows et WinUI, des marques de Microsoft.
