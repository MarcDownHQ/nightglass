# Nightglass pour Windows, macOS, Linux et Android

**Tauri 2** (Rust) pour l'app, **Svelte 5** pour l'interface, **libmpv** pour la lecture (FFmpeg, décodage GPU d3d11va sous Windows, VideoToolbox sous macOS, VA-API sous Linux). Le dossier s'appelle `windows/` pour des raisons historiques : la même app tourne sous macOS et Linux (voir [macOS](#macos), [Linux](#linux)).

## État

Sur ordinateur, Nightglass propose les fonctions suivantes. Pour les téléphones et téléviseurs, voir [Android](#android--téléphone-et-tv).

- sources M3U (URL ou fichier local), Xtream Codes et Stalker, chiffrées sur le disque, et d'autres types par des plugins WebAssembly ;
- **Accueil** avec la dernière chaîne, les programmes en cours, les films et les séries
- écrans **Live** (liste, aperçu, now / next), **Guide** (grille sur 3 h, paginée), **Movies** et **Series** (affiches, saisons, épisodes), **Search** (Ctrl+K) et **Sources** ;
- lecteur plein écran : pistes audio et sous-titres, qualité quand le flux a plusieurs pistes vidéo, chapitres, avance / retour pour les films, zapping en direct ;
- installeur NSIS avec les licences de libmpv, FFmpeg et des crates Rust ;
- mises à jour signées, proposées dans l'app.

En plus de la version macOS :

- **démarrage instantané** : le dernier catalogue et le dernier guide de chaque source sont gardés sur le disque, affichés au lancement puis rafraîchis en arrière-plan ;
- **numéros de chaîne stables** : sans `tvg-chno`, une chaîne prend sa position dans sa propre source, quelle que soit la source affichée ; avec « Toutes les sources », si plusieurs chaînes ont le même numéro, une liste permet de choisir la chaîne et sa source ;
- onglets **Recent** (10 dernières chaînes) et **Hidden** dans Live ;
- **clic droit** sur une chaîne : favori, voir dans le guide, copier l'URL du flux, masquer la chaîne ou sa catégorie (clic droit sur un onglet pour masquer une catégorie) ;
- films et épisodes **repris là où on s'était arrêté**, marqués vus (à la main ou à 92 %), rangée **Continue watching**, **épisode suivant** dans le lecteur et enchaîné à la fin ;
- **volume**, langues audio / sous-titres et hauteur de l'image choisies mémorisés d'une lecture à l'autre ;
- **liste des chaînes** commune au direct, au plein écran et à la multi-vue. La catégorie, la recherche par nom ou numéro et la position dans la liste suivent le changement d’écran. Dans le direct, cliquer sur le nom de la catégorie ou appuyer sur `T` pour voir les catégories. La flèche à droite réduit la liste aux logos. En quittant la multi-vue, revenez à la chaîne de départ ou choisissez « Voir en solo » sur une vignette. La touche `B` rappelle la chaîne précédente.
- **classement des chaînes** (bouton entonnoir à droite des onglets) : ordre de la playlist, par nom, par numéro ou les plus regardées ; filtre par pays ou langue d'après les préfixes `FR |`, `|FR|`, `[FR]`… ;
- **doublons regroupés** : « TF1 », « TF1 HD » et « FR | TF1 FHD » font une seule ligne, sur le meilleur flux ; l'étiquette de qualité ouvre la liste des flux, et si un flux tombe, le suivant prend le relais ;
- **catégories fusionnées** entre sources et préfixes (« FR | Sport » et « Sport » ne font qu'un onglet), noms de chaînes et de catégories affichés sans préfixe ;
- **plusieurs listes de favoris**, chacune son onglet, numérotée à partir de 1 (le pavé numérique y suit ces numéros) et réordonnable par glisser-déposer, `Alt+↑/↓` ou clic droit ;
- fenêtre **Organize** : ordre, noms et visibilité des catégories, listes de favoris ;
- **replay Xtream** (`tv_archive`) depuis le guide : clic sur un programme passé (icône ↺), ou « Watch from the start » sur celui en cours ; le guide garde 3 jours de passé ;
- **timeshift du direct** : pause, retour arrière (`←`) dans le tampon de mpv (300 Mo), bouton « Go live » (`L`) ;
- **rappels** : clic sur un programme à venir dans le guide ; notification Windows et bandeau « Watch » quand il commence ;
- **enregistrement** du direct (`R`) dans `VidéosNightglass` ;
- **multi-vue** 2 ou 4 chaînes (bouton à côté des onglets, ou clic droit « Add to multi-view »), une instance mpv par tuile, le son sur la tuile choisie, les tuiles échangeables (ou promues en tuile principale) et gardées d'une visite à l'autre ;
- **mini-lecteur** (`P`) : la vidéo dans sa propre petite fenêtre au-dessus des autres, l'app reste utilisable derrière (changer de chaîne, parcourir le guide) ;
- **regarder ensemble** (`Y`, sur une chaîne en direct ou en multi-vue) : un code de deux mots à donner aux autres, qui le tapent dans « Rejoindre » (`J`, de n'importe quel écran) ; leur app ouvre les chaînes de l'hôte et suit ses pauses et sa position, à quelques images près, multi-vue comprise (voir [Regarder ensemble](#regarder-ensemble)) ;
- **contrôle parental** : un PIN pour cacher des catégories (direct, films, séries), déverrouillables pour la session avec le cadenas de la barre de titre ;
- **export / import** des sources et réglages dans un fichier JSON (écran Sources ; le fichier contient les mots de passe en clair) ;
- **correspondance EPG à la main** (clic droit « Match the guide… ») pour une chaîne que le guide ne reconnaît pas ;
- écran **Home** : retour à la dernière chaîne, récentes, favoris, reprise des films et séries, rappels à venir ;
- **réglages** (roue dentée) : écran de démarrage (Home, Live ou la dernière chaîne), plein écran au lancement, taille de l'interface (`Ctrl +`/`Ctrl −`/`Ctrl 0`) ;
- **guide au clavier** : flèches de programme en programme, `Entrée` pour regarder, revoir ou se faire rappeler ;
- **recherche** dans les programmes du guide, avec « Show all » par type ;
- **erreurs lisibles** (accès refusé, serveur injoignable, flux hors ligne…) avec un bouton Retry ;
- **compte Xtream** dans Sources : expiration et connexions ;
- **manette** (Xbox ou compatible) : croix et stick pour naviguer, A/B, X pause, Y plein écran, LB/RB onglets, gâchettes volume ;
- aide des raccourcis avec `?` ou `F1` ;
- **interface en français** quand Windows l'est (anglais sinon), au choix dans les réglages ;
- **rechargement automatique** des catalogues et des guides (toutes les 12 h par défaut, réglable) quand l'app reste ouverte ;
- **reconnexion automatique** d'un direct coupé ou bloqué en mise en mémoire tampon : nouvelles tentatives après 1, 2, 4… jusqu'à 30 s, pendant environ 2 min 30 ; hors ligne, elle attend le retour du réseau ;
- **grosses playlists** : la M3U est lue pendant son téléchargement, et le guide XMLTV est écrit sur le disque puis lu en continu, sans être gardé en mémoire (50 000 chaînes en 1,2 s ; guide de 67 Mo et 291 000 programmes en 6,6 s, build de débogage).

## Transférer la lecture

1. Sur les deux écrans, ouvrez **Réglages → Appareils à proximité** et lancez la recherche. Les deux appareils doivent être sur le même réseau local, avec la détection multicast autorisée.
2. Comparez les six chiffres et choisissez **Associer** de chaque côté uniquement si les codes sont identiques. Les deux appareils se reconnaissent ensuite automatiquement.
3. Depuis l’accueil de l’appareil libre, sélectionnez **Reprendre depuis…**, ou choisissez **Transférer vers…** sur l’écran qui lit la vidéo (sur TV, **OK → Plus**). Confirmez sur l’écran de destination.

Le nouvel appareil doit disposer de la source, du plugin et des droits nécessaires. Si la chaîne ou le titre est introuvable ou ambigu, vérifiez les sources configurées et la connexion au fournisseur. Terminez tout enregistrement, toute multi-vue ou séance partagée avant le transfert. Sur ordinateur, les flux décodés dans un processus séparé par le module de déchiffrement ne peuvent pas être transférés, car le lecteur ne peut pas confirmer l’arrêt de ce décodeur.

L’appareil de départ enregistre la position et arrête le lecteur. Il doit confirmer cet arrêt avant que l’autre appareil ne demande le flux. Le **Délai de reconnexion** est de trois secondes par défaut. Réglez-le pour chaque source sur l’appareil de départ si le fournisseur met plus de temps à libérer une connexion. Seul le fournisseur sait quand une place est réellement libérée. Si la demande échoue, vérifiez les deux écrans avant de réessayer.

Les deux appareils échangent le titre et la référence du contenu en cours sur une liaison chiffrée. Les adresses de flux et les identifiants restent sur chaque appareil. Films, épisodes et replays reprennent à la position transmise. Le différé et les langues dépendent des pistes et de la durée disponible dans le nouveau lecteur. La détection est facultative. Vous pouvez l’arrêter ou oublier un appareil depuis le même écran. Les appareils hors ligne ne reçoivent aucun historique.

## Android : téléphone et TV

Un port pour Android : le même cœur Rust, la lecture passe par **Media3 (ExoPlayer)** (`PlayerPlugin.kt`) au lieu de libmpv. Le même APK choisit l’interface selon l’appareil. Sur téléphone, le réglage « Interface » permet aussi de passer en mode télévision.

- **Téléphone** (`src/phone`) : onglets en bas (Accueil, Direct, Guide, Recherche, Ma bibliothèque), films et séries depuis l’accueil, favoris et programme sous la vidéo, mini-lecteur pour le direct et la vidéo à la demande, plein écran en paysage avec verrouillage des commandes, double appui pour avancer ou reculer de dix secondes quand le flux le permet, glissement vers le bas pour réduire la vidéo, appui long pour les actions d'une chaîne ou d'un épisode, recherche, sources et réglages dans des pages.
- **Télévision** (`src/tv`, Android TV / Google TV) : tout à la télécommande. Flèches, OK, OK maintenu pour le menu, Retour ; dans le lecteur, haut et bas zappent, gauche ouvre la liste des chaînes ; les chiffres composent un numéro, et le menu latéral ou le haut de la liste des catégories du direct permet de changer de source ; un clavier à l'écran pour les champs. En plein écran, appuyez sur ← pour parcourir les chaînes sans interrompre la vidéo. Les barres indiquent la chaîne en cours et « Précédente » la dernière chaîne regardée. Les illustrations viennent du guide ou du catalogue de la source. Pour afficher ou couper les sous-titres, appuyez sur OK puis « Sous-titres », ou sur la touche CC de la télécommande. Le menu apparaît quand le flux propose une piste compatible. Quand un fournisseur demande de se connecter sur un autre appareil, scannez le code QR avec votre téléphone ou ouvrez le lien affiché et saisissez le code. Sur un ordinateur branché sur une télé, cette interface accepte aussi le clavier et la manette (A pour sélectionner, B pour revenir, Y pour ouvrir le menu de l’élément sélectionné).

Les films et séries ont une fiche (synopsis, distribution, bande-annonce ouverte dans l'app YouTube). L’interface TV a été testée sur un téléviseur TCL sous Android 8 et sur émulateur, et l’interface téléphone sur émulateur. Android 7 (API 24) minimum, pas de picture-in-picture, pas de mise à jour intégrée. Le principe des trois interfaces est décrit dans [DESIGN.md](../DESIGN.md#trois-interfaces).

### Compiler et installer (pour toi ou pour Claude)

Prérequis, une fois : **JDK 17**, le **SDK Android** avec le NDK `27.2.12479018` et la plateforme 36 (`sdkmanager "ndk;27.2.12479018" "platforms;android-36" "build-tools;36.0.0" "platform-tools"`), `rustup`, Node 24 et `adb`. Le script cherche ces outils aux emplacements habituels (`JAVA_HOME`, `ANDROID_HOME` et `NDK_HOME` les remplacent) et dit ce qui manque.

```sh
cd windows
sh scripts/android.sh check             # ce qui manque, sans rien construire
sh scripts/android.sh build armv7       # APK 32 bits (la plupart des box) -> apk/nightglass-armv7.apk
sh scripts/android.sh build aarch64     # APK 64 bits
sh scripts/android.sh install armv7     # construit puis installe sur l'appareil connecté
sh scripts/android.sh dev x86_64        # débogage sur un émulateur de téléphone, avec Vite
sh scripts/android.sh dev x86           # débogage sur un émulateur Android TV 32 bits
```

Pour se connecter à la box : Options pour les développeurs → Débogage USB ou Wi-Fi, puis `adb pair <ip>:<port>` (code à 6 chiffres) et `adb connect <ip>:<port>`. En une phrase à Claude : « compile et installe nightglass en armv7 sur ma box (ip:port) ».

Pour qu'une compilation locale arrive avec un compte Xtream déjà rempli dans « Ajouter une source » (il ne reste qu'à appuyer sur Connecter), mettre `VITE_XTREAM_SERVER`, `VITE_XTREAM_USERNAME`, `VITE_XTREAM_PASSWORD` (et `VITE_XTREAM_NAME`) dans `windows/.env.local`, que git ignore.

L'APK est signé avec la clé de release quand `NIGHTGLASS_ANDROID_KEYSTORE` (un PKCS12, alias `nightglass`) et `NIGHTGLASS_ANDROID_KEYSTORE_PASSWORD` sont définies, sinon avec la clé de debug (`~/.android/debug.keystore`, créée si besoin). Android ne remplace un APK installé que par un APK signé avec la même clé : une version de la page des releases ne s'installe pas par-dessus une build locale signée en debug, il faut d'abord désinstaller. Les APK de chaque version sont aussi sur la page des releases (workflow `android.yml`).

### Catalogue réduit

Sur Android, les gros fournisseurs listent des centaines de milliers de titres, ce qu'une box 32 bits ne tient pas en mémoire. Le **catalogue réduit** est donc **activé par défaut** (Xtream seulement) :

- Live : les catégories `FR|`, plus `US|` et `ES|` quand elles portent une plateforme ou un sport connu ;
- films et séries : seulement les catégories des plateformes connues en France (Netflix, Amazon / Prime, Disney+, Apple, Canal+, HBO / Max, Paramount, Crunchyroll, DAZN, OCS, Salto, UFC, WWE, Marvel, TF1, M6, Arte, beIN, France…), en anglais, français et espagnol ; ni arabe, ni Asie, ni autres langues ;
- le chargement se fait catégorie par catégorie, pour ne jamais tenir tout le JSON d'un coup.

**Pour le désactiver** : écran Sources → case « Catalogue réduit » (les sources se rechargent). Décochée, tout le catalogue du fournisseur est chargé, toujours catégorie par catégorie. **Pour changer la liste** : `KNOWN` en haut de `core/src/xtream.rs` (et `keep_live_category`, `keep_vod_category`, `language_ok` pour les langues), puis `cargo test -p nightglass-core`. Sur Windows et macOS, rien n'est filtré.

## Architecture

```
core/            # crate nightglass-core : fournisseurs (M3U, Xtream, Stalker), XMLTV + modèles communs, sans UI
drm/             # crate nightglass-drm : protocole de l'hôte CDM, boîtes CENC, déchiffrement, sans réseau
cdm-helper/      # binaire nightglass-cdm : héberge le module Widevine de Google hors du processus de l'app
plugin-host/     # crate nightglass-plugin-host : fournisseurs en plugins WebAssembly (wasmtime)
sync/            # crate nightglass-sync : regarder ensemble, messages, suivi de la position de l'hôte, sessions sur wyrmyon-link
plugin-example/  # un plugin d'exemple, compilé à part pour wasm32-wasip2
wit/             # provider.wit : le contrat d'un plugin
src-tauri/       # app Tauri : lecteur mpv, sources chiffrées (DPAPI), commandes appelées par l'interface
src/             # interface Svelte
```

Chaque type de source est un fournisseur (`Provider` dans `core/src/provider.rs`) : il décrit les champs du formulaire d'ajout et répond aux appels catalogue, lien de lecture, replay et épisodes. Une source enregistre l'identifiant de son fournisseur et ses réglages (`{"provider": "xtream", "config": {"server": …}}`) ; l'ancien format (`{"kind": {"xtream": …}}`) se relit toujours.

Les sources contiennent des mots de passe : la liste est chiffrée avec DPAPI pour l'utilisateur Windows courant (sur macOS : ChaCha20-Poly1305, avec une clé gardée dans le trousseau, ou dans un fichier 0600 pour les builds de dev ; sous Linux : de même, avec la clé dans le trousseau Secret Service du bureau, GNOME Keyring ou KWallet, sans lequel les sources ne se chargent pas), dans `%APPDATA%\com.marcdownhq.nightglass\sources.bin`. Le cache des catalogues et des guides (`%LOCALAPPDATA%com.marcdownhq.nightglasscatalog-*.bin`, `guide-*.bin`) est chiffré de la même façon : les URL Xtream contiennent le mot de passe. Favoris, récents, éléments masqués, positions de lecture, volume et langues restent dans le stockage de la page.

### La vidéo sous l'interface

mpv dessine dans une fenêtre enfant placée tout en bas de la fenêtre principale ([src-tauri/src/mpv.rs](src-tauri/src/mpv.rs)). La page web est transparente : là où elle ne peint rien, on voit la vidéo. L'élément qui porte l'action `videoHole` ([src/lib/video.svelte.ts](src/lib/video.svelte.ts)) découpe ce trou dans le fond et donne à mpv les marges où placer l'image.

Sur macOS, mpv ignore `wid` : il dessine via son API de rendu (OpenGL) dans un calque d'une NSView placée sous la WebView ([src-tauri/src/host_macos.rs](src-tauri/src/host_macos.rs)). Le reste (marges, trou, multivue, PiP) est le même.

Sous Linux, de même via l'API de rendu, dans une GtkGLArea posée sous la WebView par un GtkOverlay ([src-tauri/src/host_linux.rs](src-tauri/src/host_linux.rs)). Passer au PiP change la zone de fenêtre : son contexte GL est perdu, mpv refait son contexte de rendu dans la nouvelle.

### Lecture protégée

Sur Android, Media3 ouvre le flux DASH ou HLS et confie la lecture protégée à MediaDrm. Les requêtes de licence passent par une adresse locale aléatoire propre à la lecture. Le plugin les transmet au fournisseur avec le contexte de la chaîne. Aucun module à télécharger. La lecture dépend des droits du compte et de la compatibilité Widevine de l’appareil.

Sur ordinateur, une lecture qui porte un `drm` est servie par le relais ([core/src/relay/protected.rs](core/src/relay/protected.rs)) : mpv reçoit un flux clair sur 127.0.0.1 et ne sait rien du DRM.

- **Le module hors du processus.** Le module Widevine de Google est chargé par `nightglass-cdm` ([cdm-helper](cdm-helper)), un petit binaire livré à côté de l'exécutable sous le nom `nightglass-widevine` (sidecar Tauri, `bundle > externalBin`, que [src-tauri/build.rs](src-tauri/build.rs) construit à chaque build de l'app, universel sur macOS), qui le pilote par l'interface CDM de Chromium (CDM 10, hôte 10, portée depuis `content_decryption_module.h`, BSD). Un module qui plante ou se bloque n'emporte que lui : le relais le voit, la lecture échoue proprement.
- **Le protocole** ([drm/src/protocol.rs](drm/src/protocol.rs)) passe par stdin/stdout : des trames de deux longueurs, un en-tête JSON et une charge binaire. Il se limite à « initialiser, certificat, session depuis un `pssh` → challenge, licence → état des clés, échantillons chiffrés (avec clé, IV, sous-échantillons, schéma, motif) → échantillons clairs » : rien de propre à un OS ne le traverse, pour qu'un autre hôte (le CDM Linux sous émulateur, quand le module natif est refusé faute de VMP) puisse le servir tel quel.
- **La licence d'abord.** Avant de rendre la main, le relais lit le manifeste, trouve le `pssh` Widevine (celui de la lecture, sinon `ContentProtection` en DASH, `EXT-X-KEY`/`EXT-X-SESSION-KEY` en HLS, sinon le segment d'initialisation), et obtient la licence par l'export `license` du plugin. Chaque clé utilisable est essayée une fois : celle que le module ne déchiffre que dans son propre décodeur (licence exigeant un décodage sécurisé) donne l'erreur « This service requires hardware-secured decoding ». Seules les représentations vidéo dont la licence a donné la clé sont proposées ou choisies, en DASH comme en HLS, au déchiffrement seul comme au décodeur du module, le plafond de hauteur s'appliquant parmi elles. La clé d'une représentation DASH est le `cenc:default_KID` de son `ContentProtection` ou de celui de son `AdaptationSet`, sinon le `tenc` de son segment d'initialisation ; celle d'une variante HLS, le `KEYID` de son `EXT-X-KEY` Widevine, sinon le `tenc`. Quand la licence n'en donne aucune, l'ouverture échoue aussitôt : « The licence gives no key for any video quality this player can use. » C'est le cas de CStar (canalplus.com) en décembre 2026 : la licence ne donne au module pour ordinateur que la clé du son et celle du 540p, pas celles du 720p et du 1080p.
- **Manifestes sans protection.** DASH : plus de `ContentProtection` ni de `Location`, une `BaseURL` locale par représentation (`SegmentTemplate`, `SegmentTimeline`, `SegmentList`), une `SegmentBase` devient une `SegmentList` minutée par son `sidx`, et le MPD est relu à chaque demande (direct). HLS fMP4 : les clés DRM disparaissent, chaque segment est nommé avec son `EXT-X-MAP`, les `EXT-X-BYTERANGE` deviennent des adresses. HLS en MPEG-TS avec SAMPLE-AES n'est pas pris en charge et le dit.
- **Segments clairs** ([drm/src/cenc.rs](drm/src/cenc.rs), [drm/src/mp4.rs](drm/src/mp4.rs)) : chaque échantillon chiffré est retrouvé par `senc` (ou `saiz`/`saio`), `trun` et les groupes `seig` (rotation de clés), déchiffré en `cenc` ou `cbcs` en un seul aller-retour avec l'hôte et réécrit en place ; les entrées `encv`/`enca` reprennent le format de `frma`, et `sinf`, `pssh`, `senc`, `saiz`, `saio`, `seig` deviennent `free`, sans déplacer un seul offset.
- **Vidéo réservée au décodeur du module.** Le module de Google pour ordinateur refuse (`kNoKey`) de déchiffrer seul un échantillon de plusieurs sous-échantillons, la forme d'une image vidéo, même quand la licence le permettrait (`SW_SECURE_CRYPTO`) : la vidéo ne sort alors de lui que décodée, par `DecryptAndDecodeFrame`, comme dans Chrome. Chaque clé vidéo est essayée ainsi avant la lecture, avec le schéma du flux (`cenc` ou `cbcs`, lu dans le premier segment d'initialisation vidéo : le module retient pour une clé le schéma du premier échantillon qu'il déchiffre avec elle) ; quand elle est refusée, la vidéo passe par le décodeur du module, sur le processeur seulement (pas de décodage matériel possible dans ce cas). Le relais tire alors lui-même le flux, DASH (adressé par `SegmentTemplate`) ou HLS fMP4 (`EXT-X-MAP`, `EXT-X-BYTERANGE`, Widevine en `SAMPLE-AES-CTR` ou `SAMPLE-AES`, rendus audio séparés ou son mêlé à la variante), en direct ou non : une seule représentation ou variante vidéo, sans débit adaptatif, la plus haute jusqu'à 1080p en plein écran, 720p ou 540p pour une tuile de la mosaïque. Quand le décodeur cesse de prendre sa clé en cours de lecture (`kNoKey` au-delà de quelques secondes, après une rotation de clés ou un renouvellement de licence qui l'a retirée), le relais passe à la représentation ou variante inférieure suivante dont il a la clé, depuis le segment refusé, et échoue avec le même message quand il n'y en a plus ; si la taille des images change, le flux Matroska continue à la même adresse et mpv le rouvre (courte coupure). Le HLS en MPEG-TS et l'AES-128 sont refusés par leur nom. Aux coupures `EXT-X-DISCONTINUITY` (publicité insérée par le serveur, changement de programme), chaque séquence garde les temps de ses échantillons entre eux et se place en bloc sur la ligne de temps de sa playlist (somme des `EXTINF`, ou `EXT-X-PROGRAM-DATE-TIME`), jamais avant la fin de la précédente : les horodatages restent continus et croissants, qu'ils reculent, avancent ou repartent de zéro. L'image et le son d'une même séquence prennent le même décalage quand leurs horloges s'accordent à 100 ms près, chacun le sien sinon, calé sur sa playlist. Le décodeur rend ses dernières images puis repart de zéro, ou est rouvert si la configuration du codec change ; la numérotation des séquences tient d'un rechargement à l'autre, avec ou sans `EXT-X-DISCONTINUITY-SEQUENCE`, et un saut dans un VOD tombe sur le repère du segment visé. En DASH, chaque période place déjà ses échantillons par son début et son `presentationTimeOffset`. Les échantillons vidéo vont au décodeur du module (le H.264 avec codes de départ et jeux de paramètres, comme Chrome le lui passe), le son au déchiffrement seul ; les images reviennent par une mémoire partagée avec l'assistant, jamais par son tube ni par le disque, et le relais les remet à mpv avec le son compressé et leurs horodatages dans un flux Matroska en mémoire, lu par les rappels de flux de libmpv (`nightglass-cdm://`), sans socket. Le module 4.10.3112.0 décode H.264 jusqu'au profil High (8 bits, 4:2:0), VP9 profils 0 et 2 (8, 10 et 12 bits) et AV1 Main (8 et 10 bits), tous en 4:2:0 ; il ne décode ni H.264 High 10, 4:2:2 ou 4:4:4, ni VP9 et AV1 en 4:4:4, ni HEVC, que le relais refuse dès l'ouverture avec le profil en cause. Les images de 10 ou 12 bits passent à mpv avec leur format et les couleurs du flux (`colr`, `vpcC`, VUI du SPS H.264 : primaires, transfert, matrice, plage), et mpv les convertit sur le GPU. Un VOD ou un replay décodé se déplace dans mpv comme un autre : le flux porte sa durée et un repère par segment vidéo, un saut repart du segment visé (décodeur remis à zéro, depuis l'image clé) et mpv cherche l'image exacte. mpv garde la synchro, le direct, l'incrustation et la mosaïque ; un direct décodé ne se rembobine que sur le cache. Sur un Ryzen 7 7800X3D, un flux 1080p H.264 coûte environ 18 % d'un cœur (12 % de décodage dans le module, 6 % de relais), quatre tuiles en 480p environ 16 %, quatre en 720p environ 35 %. C'est le cas des directs M6+ (M6, W9, Gulli, 6ter) et RMC BFM Play (RMC Story, RMC Découverte, RMC Life, HLS `SAMPLE-AES` avec les coupures publicitaires de Broadpeak) en novembre 2026.

### Regarder ensemble

L'hôte lance la synchronisation sur une chaîne en direct ou en multi-vue (`Y`, ou « Synchroniser » : sous la chaîne dans Live, dans le lecteur plein écran, dans la barre de la multi-vue) : l'app affiche un code comme `1234567-guitarist-revenge`, à copier ou à lire. Les invités le tapent dans « Rejoindre » (`J`), avec des espaces ou des tirets. Plusieurs invités peuvent rejoindre le même code.

Sur la télé, pendant le direct, appuyez sur OK puis choisissez « Regarder ensemble » pour afficher le code. Pour rejoindre une session, ouvrez le menu latéral et choisissez « Rejoindre une synchro ». Tapez les sept chiffres, puis une touche par lettre de chaque mot, comme sur un clavier téléphonique. Par exemple, tapez 4 8 4 pour « gui », choisissez « guitarist » avec OK, puis 7 3 8 pour « rev » et choisissez « revenge ». Vérifiez le code avant de valider. Les suggestions viennent des listes de mots de Wyrmyon et restent sur l’appareil.

- **Appairage** : le code passe par le serveur public de [magic-wormhole](https://magic-wormhole.readthedocs.io/) (le « mailbox »), puis chaque invité parle à l'hôte en direct par [iroh](https://iroh.computer/) (QUIC), avec les relais de n0 en secours. Aucun serveur à nous. Le crate `wyrmyon-link` fait les deux.
- **Un essai par code** : un mauvais code fait échouer l'échange de clés des deux côtés. L'hôte arrête alors de laisser entrer qui que ce soit avec ce code (« Nouveau code » en donne un autre) ; les invités déjà là restent synchronisés.
- **Ce qui est suivi** : la position est l'heure de l'image chez le diffuseur (`EXT-X-PROGRAM-DATE-TIME` du HLS), pas la position dans le fichier, qui diffère d'un appareil à l'autre. Un direct sans ces dates ne se synchronise pas (« En attente de l'hôte »). Cette heure peut avancer de quelques secondes sur l'heure réelle (vu sur des matchs) : elle ne se compare qu'entre lecteurs, jamais avec l'horloge du système.
- **Comment** : l'hôte envoie son état chaque seconde (et tout de suite à une pause, un saut ou un changement de chaîne) ; l'invité mesure l'écart entre les deux horloges par des allers-retours. Plus de 2 s d'écart : un saut, s'il reste dans le tampon de l'invité (sinon « Hors de portée ») ; entre 80 ms et 2 s : lecture à 0,97 ou 1,03 jusqu'à moins de 30 ms ; en dessous, rien.
- **La chaîne** : l'invité n'a rien à ouvrir avant de rejoindre. Son app trouve dans ses propres sources le même flux que l'hôte, du même type de source et avec le même identifiant, passe sur Live et le lance, comme un changement de chaîne ordinaire (sans passer en plein écran). Sans lui : « Pas dans vos sources : … », et l'invité reste connecté ; une source chargée plus tard est essayée à nouveau.
- **Flux de secours** : un changement de flux automatique (doublons regroupés, un flux qui tombe) n'est jamais un geste de l'invité. Si le flux de l'hôte tombe chez l'hôte, les invités passent au flux de secours qu'il prend. Si le flux de l'hôte tombe chez un invité, l'invité ne passe pas à un autre flux : « Le flux de l'hôte ne passe pas chez vous », avec « Réessayer ».
- **Désynchronisé** : un invité qui met en pause, avance, recule ou change de chaîne lui-même (seulement ses propres gestes) n'est plus suivi, mais reste connecté ; « Resynchroniser » (`J`) le remet sur l'hôte. « Quitter » le déconnecte. Quand l'hôte arrête, les invités le voient.
- **Multi-vue** : l'hôte partage chaque tuile (`tile0` à `tile3`), dans l'ordre de la grille, avec 2 ou 4 places, la disposition (égale ou principale) et la tuile entendue. Sur ordinateur, l'invité ouvre la même multi-vue, et chaque tuile suit celle de l'hôte, avec sa propre horloge de flux ; ses préférences de multi-vue ne changent pas. Changer une tuile, l'ordre, la disposition ou fermer la multi-vue désynchronise ; choisir la tuile entendue, non. Sur Android (sans multi-vue), le lecteur suit la tuile entendue de l'hôte.
- **La carte** : en haut à droite, elle se replie en une pastille (« – », ou toute seule quelques secondes après que tout va bien : invité synchronisé, hôte avec des invités) et se rouvre d'un clic, ou toute seule quand il y a quelque chose à voir.
- **Via l'hôte** : un invité qui n'a pas une chaîne de l'hôte peut la regarder à travers l'hôte, si celui-ci l'a permis (Réglages, « Regarder ensemble », éteint par défaut). Ses chaînes en direct passent alors par le relais, qui garde la dernière minute de chaque segment HLS reçu, rangé par l'heure de sa première image chez le diffuseur (`EXT-X-PROGRAM-DATE-TIME`). L'invité dit à l'hôte les vues qu'il ne peut pas ouvrir ; l'hôte lui propose celles qu'il garde et lui en annonce les segments ; l'invité demande ceux des 20 dernières secondes puis chaque nouveau, et son relais en fait un direct HLS en 127.0.0.1, daté de la même façon : le lecteur l'ouvre comme une chaîne (« via l'hôte ») et la synchronisation marche comme pour les autres. L'hôte voit ce qu'il envoie à chaque invité. Jamais pour une chaîne protégée (Widevine, déchiffrée ou non), ni pour une chaîne qu'un plugin garde pour lui (interface `sharing`), ni pour une liste chiffrée en AES-128, des pistes séparées ou un flux sans dates. Le réglage prévient que partager un abonnement IPTV avec des gens qui n'en ont pas peut enfreindre les conditions du fournisseur.
- **Réparation entre invités** : pendant une synchronisation, les chaînes en direct de chacun (hôte et invités) passent par le relais, qui garde leur dernière minute comme pour « Via l'hôte ». Chaque invité annonce à l'hôte les segments qu'il garde des vues de l'hôte qu'il joue lui-même, avec l'empreinte (FNV-1a) du plus récent. Quand le serveur refuse un segment, ou qu'il n'arrivera pas avant que le lecteur en ait besoin (sa position, plus 2 s de tampon ; la durée du segment si la position est inconnue), le relais le demande au groupe tout en le redemandant au serveur, et sert la première réponse entière : le lecteur ne voit pas de trou. Les invités ne parlent qu'à l'hôte : il répond de son propre relais ou demande le segment à un invité qui l'a annoncé, puis le fait suivre. Deux membres ne s'aident que si leurs empreintes du même segment (même heure chez le diffuseur) sont égales : une même chaîne peut être encodée autrement d'un abonnement à l'autre. Jamais pour une chaîne protégée ni pour une chaîne qu'un plugin garde pour lui : le relais n'en garde rien. Une chaîne en direct ouverte sans partage avant le début de la synchronisation (lecteur principal ou tuile) est rouverte à ce moment-là, sans compter comme un changement de chaîne ; une chaîne protégée ou jouée via l'hôte reste telle quelle.
- **Flux MPEG-TS continus** : une chaîne partagée servie en un seul flux TS (sans playlist) passe aussi par le relais, qui la découpe au passage en morceaux de 2 s ([core/src/relay/mpegts.rs](core/src/relay/mpegts.rs)) : chaque morceau commence au premier paquet PES de la première piste vidéo décodé au-delà d'une ligne de la grille (DTS, sinon PTS ; les lignes ne font qu'avancer, et un flux dont l'horloge recule de plus d'une ligne repart de là), précédé de la dernière PAT et des dernières PMT, et porte le nom de sa ligne. L'horloge du diffuseur est celle des PTS du flux, placée à la valeur la plus proche de l'heure (les PTS font le tour en 26,5 h) : deux membres qui ouvrent la même chaîne à des moments différents coupent les mêmes octets, que l'hôte peut passer à un invité « via l'hôte » et que les membres se prêtent par empreinte comme des segments HLS. Pendant une synchronisation, quand le serveur d'un flux en direct (sans longueur annoncée) cesse d'envoyer, le relais continue le flux du lecteur à l'octet près dans le morceau en cours, puis avec les suivants, de son propre relais ou demandés au groupe un par un, et rouvre le flux en attendant ; un morceau qui manque encore après 2 s laisse place au suivant gardé (le paquet entamé complété par du bourrage), et au bout de 30 s sans rien, le flux s'arrête. Le lecteur reste ensuite sur ces morceaux, un morceau environ derrière le direct. Le direct d'un invité date chaque morceau de sa ligne, soit au plus une image d'écart avec l'hôte. Hors synchronisation, le relais découpe le flux sans rien en garder : un flux ouvert avant qu'elle commence garde ses morceaux dès son début.
- **Protocole** : `nightglass-sync-v2`. Les messages (état, horloge, vues manquantes, offres, segments annoncés, demandés et leurs empreintes) passent en JSON sur le canal de `wyrmyon-link`, 64 Kio au plus chacun ; un segment passe sur un flux QUIC à lui sur la même connexion, derrière un petit en-tête (vue, heure du segment, longueur), pour ne jamais retarder les messages ni la mesure des horloges. Une version 1 en face est refusée comme une autre app (« Ce code n'est pas un code de synchronisation »).

Le moteur tourne côté Rust (`sync/`, et `src-tauri/src/sync.rs` qui le nourrit des événements `mpv` du lecteur principal et `tile` des tuiles, et l'expose en commandes `sync_*` et en événement `sync`) ; la page dit ce que montre chaque lecteur (`sync_views`) et quand l'utilisateur reprend la main, et ouvre les chaînes de l'hôte. Les segments gardés pour les invités vivent dans [core/src/relay/pool.rs](core/src/relay/pool.rs), le direct d'un invité dans [core/src/relay/restream.rs](core/src/relay/restream.rs), la réparation entre membres dans [sync/src/session/coop.rs](sync/src/session/coop.rs). Les tests de `cargo test -p nightglass-sync` montent un serveur mailbox local et relient un hôte à ses invités sans aucun serveur public, jusqu'à une vue passée par l'hôte et des pertes différentes chez chacun qui se réparent entre eux.

## Plugins

Un plugin ajoute un type de source sans toucher au code de l'app : c'est un composant WebAssembly qui implémente le monde `provider` de [contract/wit/provider.wit](../contract/wit/provider.wit). Il se décrit (`describe` : identifiant, nom, champs du formulaire, préréglages) et répond aux mêmes appels que les fournisseurs intégrés (`load-catalog`, `stream-url`, `catchup-url`, `episodes`, `movie-url`, `episode-url`). Le contrat en est à la version 0.6.1. Trois interfaces sont facultatives : `filter`, `license` et `sharing`, qu'un plugin n'exporte que s'il s'en sert (voir « Filtre », « Partage » et « Contenus protégés » plus bas) ; l'app regarde ce qu'il exporte au chargement, et un appel à une interface absente échoue. Un plugin compilé pour 0.5.0, qui exportait `filter` et `license` depuis son monde, se charge toujours, et le restera au moins jusqu'à la version suivante de l'app ; un plugin plus ancien ne se charge plus. Les règles d'évolution du contrat sont dans [contract/README.md](../contract/README.md).

Au lancement, l'app charge chaque `.wasm` de `%APPDATA%\com.marcdownhq.nightglass\plugins` (sur macOS : `~/Library/Application Support/com.marcdownhq.nightglass/plugins` ; sous Linux : `~/.local/share/com.marcdownhq.nightglass/plugins`). L'écran Sources montre ce dossier et ce que chaque fichier a donné, et le gère sans passer par les fichiers : « Fichier » y copie les `.wasm` choisis (un fichier du même nom est remplacé, un fichier qui ne se charge pas n'est pas copié), la corbeille d'un plugin le supprime du dossier, et « Recharger » relit le dossier après qu'on y a touché à la main. L'app n'a pas à redémarrer : les sources des plugins touchés sont rechargées. Ce que les plugins ont stocké reste dans `plugin-data`, retrouvé si le plugin revient. Un plugin ne remplace pas un fournisseur intégré : un identifiant déjà pris est refusé.

Sur Android, ouvrir **Sources → Plugins** (sur un téléphone sans source, choisir **Plugins** dès l’accueil). Après l’installation, choisir le nouveau fournisseur dans **Ajouter une source**. Les identifiants restent sur l’appareil d’origine.

- **Fichier** ouvre le sélecteur de documents d’Android. Sur une télévision sans sélecteur, copier le fichier dans le dossier affiché puis rouvrir **Fichier** pour le sélectionner. Avec ADB, par exemple, après avoir ouvert cet écran une première fois :
  `adb push mon-plugin.wasm /sdcard/Android/data/com.marcdownhq.nightglass/files/Download/`.
- **Adresse URL** accepte un lien direct vers un fichier `.wasm` en HTTPS, ou en HTTP sur une adresse IPv4 privée du réseau local.
- **Envoyer depuis un téléphone** sur la télévision (**Recevoir par QR code** ailleurs) affiche un code à scanner sur le même réseau. Choisir le fichier dans le navigateur, l’envoyer puis confirmer sur l’appareil destinataire. Le code expire au bout de cinq minutes, après un fichier ou dès que la fenêtre se ferme. Le transfert se fait directement en HTTP sur le réseau local. Utiliser un réseau et un plugin de confiance.

La taille maximale d’un fichier reçu par ces méthodes est de 16 Mo.

Un plugin tourne dans un bac à sable : pas de fichiers, pas de variables d'environnement, pas de sockets. Il ne sort que par `http.send` (http et https, faite par l'app), `storage` et `log`. Chaque appel a sa propre instance, 256 Mo de mémoire et 5 minutes au plus (10 secondes pour `describe`, 30 pour `filter` et `license`) ; une réponse HTTP ne dépasse pas 128 Mo. Les adresses de flux qu'il renvoie restent sur le réseau (http, https, rtmp, rtsp, rtp, udp, srt, mms) ; celles des guides, logos et affiches sont en http(s). Les plugins se chargent en arrière-plan : la fenêtre s'ouvre sans les attendre.

Ce que le contrat offre en plus des appels de base :

- **Poignée de main d'un navigateur.** Certains serveurs refusent tout client dont la poignée de main TLS n'est pas celle d'un navigateur, quels que soient les en-têtes. Une requête avec `browser` (`chrome`, `edge`, `firefox`, `safari`) part avec celle de ce navigateur, et ses en-têtes par défaut ; ceux du plugin passent par-dessus. L'app la fait avec wreq (BoringSSL), dans [core/src/http.rs](core/src/http.rs).
- **Relais.** `stream-url`, `catchup-url`, `movie-url` et `episode-url` rendent une `playback` : le lien, des en-têtes pour chaque requête du flux, et au besoin un `relay`. Le lecteur ouvre alors une adresse en 127.0.0.1 et l'app va chercher le flux à sa place ([core/src/relay.rs](core/src/relay.rs)), avec ces en-têtes et le navigateur demandé. Les listes HLS sont réécrites pour que chaque liste, segment et clé repasse par le relais. Il faut `resolves-streams` pour que `stream-url`, `movie-url` et `episode-url` soient appelés ; seuls les flux http(s) se relaient ; DASH n'est pas réécrit. Une réponse refusée (403) ou d'un serveur débordé (502, 503) est redemandée une fois : des CDN comme celui de Dailymotion refusent au hasard une requête sur vingt environ.
- **Pistes.** `playback.tracks` ajoute des flux joués avec le principal, chacun avec sa langue (ISO 639) et son titre : l'audio d'une vidéo sans son, d'autres langues, des sous-titres, comme les rendent YouTube ou Dailymotion. Le lecteur les ouvre ensemble (un EDL de mpv), avec les mêmes en-têtes et le même relais ; les préférences de langue de mpv choisissent parmi elles, la première à défaut. Plusieurs pistes vidéo (des hauteurs différentes) se choisissent dans le menu Qualité du lecteur, de la plus haute à la plus basse, sous leur titre s'il y en a un, sinon sous leur hauteur, leur cadence au-delà de 30 i/s et leur codec (« 1080p60 VP9 ») ; la hauteur choisie est reprise au film suivant qui en a une. mpv ouvre chaque piste de l'EDL pour la lire, mais ne télécharge ensuite que celles qui sont choisies.
- **Filtre.** Avec `relay.filter`, chaque réponse du flux passe par l'interface `filter` du plugin (adresse, type, corps entier) avant le lecteur : pour un serveur qui déguise ses segments, par exemple. Le relais lit alors chaque réponse en entier, sans `Range` : une liste à plages d'octets (`EXT-X-BYTERANGE`) ne se filtre pas. Sans filtre, il passe la réponse au fil de l'eau, `Range` compris, et reconnaît une liste HLS à sa première ligne même sous un autre nom ou un autre type.
- **Partage.** Quand l'hôte d'une synchronisation laisse passer ses chaînes aux invités qui ne les ont pas, l'app demande à l'interface `sharing` du plugin, s'il l'exporte, si une chaîne peut l'être (`shareable`) ; sans elle, toute chaîne en clair peut l'être, une chaîne chiffrée jamais. Le plugin d'exemple garde pour lui les chaînes marquées `"private": true`.
- **Stockage.** Comme chaque appel repart d'une instance neuve, `storage` garde ce qui doit durer d'un appel à l'autre : un jeton de connexion, des cookies, l'état d'une lecture que suit `filter`. Une valeur est du texte, avec au besoin une durée de vie en secondes ; avec `persist`, elle survit au redémarrage, dans `plugin-data/<identifiant>.json` à côté du dossier `plugins`, sinon elle s'oublie quand l'app se ferme. Chaque plugin ne voit que ses clés, communes à toutes ses sources : une clé de 256 octets au plus, une valeur de 1 Mo, 16 Mo en tout. Pendant `describe`, le plugin n'a pas encore d'identifiant : `get` ne rend rien et `set` échoue. Un fichier qui ne se lit pas comme du JSON est mis de côté en `<identifiant>.<date>.json.bad` ; un fichier que le disque refuse de lire n'est jamais écrasé, et `set` échoue tant qu'il le reste. Une valeur `persist` qui ne s'écrit pas n'est pas gardée. Le plugin d'exemple y garde sa liste et la redemande avec `If-None-Match`.
- **Programmes.** `catalog.programmes` porte des entrées de guide, rattachées aux chaînes par `epg-id` : une source qui connaît l'heure de ses événements n'a pas à servir de fichier XMLTV.
- **Films et épisodes à la lecture.** Avec `resolves-streams`, l'app demande `movie-url` ou `episode-url` au moment de jouer, pour des liens signés qui expirent. Le `stream` d'un film ou d'un épisode est alors un texte quelconque que le plugin relit dans cet appel (un identifiant, du JSON), pas forcément une adresse ; sans `resolves-streams`, il doit être une adresse de flux.
- **Replay.** `channel.catchup-window` donne en secondes ce que le serveur garde de son passé : quelques heures pour un direct, des jours pour un serveur Xtream.
- **Émissions datées.** La saison et le numéro d'un épisode sont facultatifs, et `aired` (Unix secondes) donne sa date de diffusion : un journal ou un magazine s'affiche avec sa date plutôt qu'avec un faux numéro.
- **Chapitres.** `playback.chapters` donne les chapitres d'un film ou d'un épisode : un début en secondes depuis le début du flux et un titre. L'app les trie, écarte ceux sans titre ou sans début lisible, les marque sur la barre de progression (le survol donne leur titre), les liste dans un menu Chapitres, affiche le titre du chapitre en cours, et `Page ↑` / `Page ↓` passent au précédent ou au suivant.
- **Demande de connexion.** L'erreur `action-required` porte un `prompt` : ce que l'utilisateur doit faire hors de l'app (`message`), au besoin une adresse à ouvrir (`url`, en http(s)) et un code à y saisir (`code`), comme la connexion d'une télé sur un autre appareil. Quand `load-catalog` la renvoie, l'écran Sources montre la demande sous la source : le message, l'adresse qui s'ouvre dans le navigateur du système, le code en grand à copier et un bouton Réessayer. Avec `retry-in` (ramené entre 2 s et 1 h), l'app redemande le catalogue toutes les `retry-in` secondes tant que la demande est affichée ; elle s'arrête quand le plugin répond autre chose ou que la source est retirée. Une source dont le plugin attend dès l'ajout est ajoutée quand même. Renvoyée par `stream-url`, `catchup-url`, `movie-url` ou `episode-url`, la demande s'affiche dans une fenêtre, de la même façon, avec un bouton Annuler : l'app redemande la lecture toutes les `retry-in` secondes et la lance dès que le plugin répond ; annuler ou lancer autre chose arrête de redemander.
- **Contenus protégés (Widevine).** Sur Android, la prise en charge est native. Sur ordinateur, une chaîne, un film ou un épisode marqué `protected` est chiffré : il reste grisé tant que le réglage « Contenus protégés (Widevine) » est désactivé (il l'est par défaut), et le lancer quand même ouvre une fenêtre qui le dit, avec un bouton qui active le réglage puis le lit. L'activer télécharge chez Google, à la demande de l'utilisateur seulement et jamais d'un plugin, le module Widevine de Google (environ 20 Mo), vérifié contre la clé Widevine épinglée avant d'être gardé dans `widevine/<version>` à côté du dossier `plugins` ([core/src/widevine.rs](core/src/widevine.rs)) ; le désactiver l'efface. Sa lecture porte alors un `drm` : le système de clés (`widevine`), le manifeste (`dash` ou `hls`), au besoin le certificat de service et une boîte `pssh` que ni le manifeste ni les segments ne portent, et un `context` que l'app ne lit pas et rend au plugin. Chaque message du CDM (demande de licence, renouvellement, libération ou certificat) passe par l'interface `license` du plugin avec ce contexte et l'adresse du flux : le plugin l'envoie à son serveur de licences comme le service le veut (en-têtes, jeton, JSON) par `http.send`, et rend les octets de la licence. Une lecture chiffrée est toujours relayée, donc en http(s). Le déchiffrement passe par le relais (voir « Lecture protégée » plus haut).
- **Durée, vignette, expiration.** Un film ou un épisode peut donner sa durée (`duration`, en secondes) et la fin de sa disponibilité (`available-until`, Unix secondes), un épisode sa propre image (`thumbnail`, en http(s)). L'app les garde dans le catalogue mais ne les affiche pas encore.

En Rust, un plugin dépend de la crate [nightglass-plugin](../contract/README.md) (le contrat et ses liaisons, avec les fonctionnalités Cargo `filter` et `license`) ; partir de [plugin-example](plugin-example/src/lib.rs) (une liste de chaînes, de films et de séries en JSON ; un film peut y porter ses chapitres, une chaîne ou un film `protected` sa licence à l'adresse `license`, et le réglage `pending` à `yes` fait attendre une connexion pour voir la demande) :

```powershell
rustup target add wasm32-wasip2
cd plugin-example
cargo build --release --target wasm32-wasip2
copy target\wasm32-wasip2\release\nightglass_plugin_example.wasm "$env:APPDATA\com.marcdownhq.nightglass\plugins\"
```

ou ajouter ce `.wasm` depuis l'écran Sources.

Tout langage qui produit un composant WebAssembly (WASI 0.2) convient : le contrat est aussi publié comme paquet WIT sur ghcr.io, à récupérer avec `wkg` (voir [contract/README.md](../contract/README.md)).

## Prérequis

```powershell
winget install Microsoft.VisualStudio.BuildTools --override "--wait --passive --add Microsoft.VisualStudio.Workload.VCTools --includeRecommended"
winget install Rustlang.Rustup
winget install OpenJS.NodeJS.LTS
winget install Kitware.CMake LLVM.LLVM   # BoringSSL, pour les requêtes avec la poignée de main d'un navigateur
```

## Compiler et lancer

```powershell
cd windows
npm install
npm run fetch-libmpv   # libmpv-2.dll, variante LGPL (zhongfly/mpv-winbuild), dans src-tauri/lib
npm run tauri dev
```

`npm run tauri build` produit l'installeur dans `target/release/bundle/nsis/`. Il installe pour l'utilisateur courant, dans `%LOCALAPPDATA%\Nightglass`, sans droits administrateur.

### macOS

```sh
brew install rustup node cmake && rustup default stable
cd windows
npm install
npm run fetch-libmpv:mac   # libmpv et ses bibliothèques, LGPL (media-kit/libmpv-darwin-build), dans src-tauri/lib/macos
npm run tauri dev
```

`npm run tauri build -- --target universal-apple-darwin` (après `rustup target add x86_64-apple-darwin`) produit `Nightglass.app` et le `.dmg` dans `target/universal-apple-darwin/release/bundle/`. L'app est signée ad hoc, sans hardened runtime (qui refuserait de charger libmpv signé ad hoc) : sans identité Developer ID ni notarisation, macOS demande au premier lancement de l'autoriser dans Réglages Système → Confidentialité et sécurité. Le workflow signe et notarise dès que les secrets Apple existent (voir [Signature de code](#signature-de-code)).

### Linux

```sh
# Arch : sudo pacman -S rustup nodejs npm webkit2gtk-4.1 mpv cmake clang
# Debian, Ubuntu : sudo apt install libwebkit2gtk-4.1-dev libgtk-3-dev librsvg2-dev libdbus-1-dev pkg-config libmpv2 cmake libclang-dev
cd windows
npm install
npm run tauri dev
```

L'app charge la libmpv du système (`libmpv.so.2`), rien à télécharger. `npm run tauri build` produit un `.deb` et un `.rpm` dans `target/release/bundle/`, qui dépendent du paquet libmpv de la distribution. `sh scripts/arch-package.sh <le .deb> <dossier>` en fait un paquet Arch (`.pkg.tar.zst`, avec [nfpm](https://nfpm.goreleaser.com/)) aux noms de dépendances d'Arch. `sh scripts/appimage.sh` produit l'AppImage, qui embarque la libmpv du système qui la construit et ce qu'elle charge : les releases la construisent sur Ubuntu 24.04. Il faut un trousseau Secret Service actif (GNOME Keyring, KWallet) pour garder la clé des sources.

## Publier une version

Les workflows [Windows](../.github/workflows/windows.yml), [macOS](../.github/workflows/macos.yml) et [Linux](../.github/workflows/linux.yml) vérifient et construisent l'app à chaque PR et à chaque push sur `master`, puis installent chaque paquet et lancent l'app : l'installeur Windows en silence (puis le désinstalleur), le `.dmg` et l'archive de mise à jour Mac, le `.deb` sur Ubuntu et Debian, le `.rpm` sur Fedora, le paquet Arch sur Arch et l'AppImage sur les quatre, dans des conteneurs sans mpv (`scripts/linux-smoke.sh`), où le `.deb`, le `.rpm` et le paquet Arch doivent l'amener par leurs dépendances. Une release attend ces vérifications. Une PR qui touche à l'empaquetage (les workflows, `scripts/`, la configuration Tauri, la version) lance aussi [Release](../.github/workflows/release.yml) sans rien publier : son artefact `release-dry-run` contient ce que la release publierait, `SHA256SUMS` signé et les notes compris. Les actions des workflows sont épinglées à un commit ; Dependabot propose leurs mises à jour. L'installeur, le `.dmg`, le `.deb`, le `.rpm` et l'AppImage sont dans les artefacts des runs. Une version sort pour les trois plateformes à la fois ([Release](../.github/workflows/release.yml)) :

Chaque PR qui change quelque chose pour les utilisateurs ajoute une ligne sous `[Unreleased]` dans [`CHANGELOG.md`](../CHANGELOG.md), en anglais : la section d'une version devient ses notes de release. Le skill `release` (`.claude/skills/release`) déroule tout ; à la main :

1. Sur une branche `release-<version>` : `scripts/release.sh bump <version>` date la section `[Unreleased]` et monte la version dans `src-tauri/tauri.conf.json`, `src-tauri/Cargo.toml`, `package.json` et les deux fichiers de verrouillage. Ouvrir la PR, attendre les workflows, la fusionner.
2. Sur `master` à jour : `scripts/release.sh tag` vérifie la version et le changelog, crée le tag `v<version>` et le pousse. Les anciens tags `windows-v*` ne déclenchent plus rien.
3. Le workflow construit l'app pour chaque plateforme et crée une release **brouillon** avec l'installeur Windows, le `.dmg`, l'archive de mise à jour Mac (`Nightglass.app.tar.gz`), le `.deb`, le `.rpm`, le paquet Arch et sa signature, l'AppImage, `latest.json` et `SHA256SUMS` signé, avec la section du changelog pour notes : la relire sur GitHub, puis la publier.
4. Déclarer l'installeur publié à Microsoft (voir [Faux positif Defender](#faux-positif-defender-à-faire-à-chaque-version)).

Une fois la release publiée, les copies installées proposent la mise à jour dans leur barre de titre (bouton « Update ») : l'app lit `releases/latest/download/latest.json`, télécharge l'installeur (l'archive `.app` sur Mac, le `.deb`, le `.rpm` ou l'AppImage selon ce qui est installé sous Linux), vérifie sa signature et s'installe, puis redémarre. Sous Linux, l'installation d'un `.deb` ou d'un `.rpm` passe par `pkexec`, qui demande le mot de passe administrateur ; l'AppImage se remplace elle-même. Le paquet Arch ne se met pas à jour depuis l'app : il passe par `pacman -U` avec le paquet de la nouvelle release, et `pacman-key` vérifie sa signature une fois la clé de release ajoutée (`pacman-key --add nightglass-release-key.asc`, puis `pacman-key --lsign-key 2EFE96614E8CCABBBDD9390FBB8BBD54360048DB`). Ce fichier vient de la dernière release publiée : il liste toutes les plateformes, d'où une seule release pour toutes.

La signature des mises à jour utilise une paire de clés Tauri :

- la clé publique est dans `src-tauri/tauri.conf.json` ;
- la clé privée et son mot de passe sont dans les secrets du dépôt (`TAURI_SIGNING_PRIVATE_KEY`, `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`), avec une copie hors du dépôt.

**Perdre la clé privée empêche toute mise à jour** des copies déjà installées : il faudrait réinstaller à la main. Une build locale n'a pas besoin de la clé ; pour produire aussi le `.sig`, ajouter `--config src-tauri/tauri.updater.conf.json` avec la clé dans `TAURI_SIGNING_PRIVATE_KEY`.

Chaque release porte aussi `SHA256SUMS`, l'empreinte de chaque fichier, signée par la clé GPG de release dans `SHA256SUMS.asc`. La clé publique est [`nightglass-release-key.asc`](../nightglass-release-key.asc), à la racine du dépôt et jointe à chaque release, empreinte `2EFE 9661 4E8C CABB BDD9 390F BB8B BD54 3600 48DB`. La clé privée et sa phrase de passe sont dans les secrets du dépôt (`RELEASE_GPG_KEY`, `RELEASE_GPG_PASSPHRASE`), avec une copie hors du dépôt ; le workflow refuse une clé d'une autre empreinte. Pour vérifier un téléchargement :

```sh
gpg --import nightglass-release-key.asc
gpg --verify SHA256SUMS.asc SHA256SUMS
sha256sum --check --ignore-missing SHA256SUMS
```

### Signature de code

La signature macOS est payante et s'active seule dès que ses secrets existent ; sans eux, l'app reste signée ad hoc.

Apple Developer Program : le certificat « Developer ID Application » exporté en `.p12`, en base64 dans `MACOS_CERTIFICATE_P12`, son mot de passe dans `MACOS_CERTIFICATE_PASSWORD`. L'app est alors signée avec, sous hardened runtime ([`Entitlements.plist`](src-tauri/Entitlements.plist) laisse l'aide CDM charger la bibliothèque Widevine de Google). Avec en plus une clé d'API App Store Connect (rôle Developer) : le `.p8` en base64 dans `APPLE_API_KEY_P8`, son identifiant dans `APPLE_API_KEY_ID`, l'émetteur dans `APPLE_API_ISSUER_ID`, l'app et le `.dmg` sont notarisés et agrafés, et les notes de release ne parlent plus de l'autorisation au premier lancement. La vérification d'installation contrôle alors `spctl` et l'agrafe.

L'exe Windows n'est pas signé : Windows affiche l'avertissement SmartScreen à l'installation.

### Faux positif Defender, à faire à chaque version

Un exe non signé et tout neuf peut être bloqué au lancement par Defender (par exemple `Trojan:Win32/Bearfoos.A!ml` : `!ml` = verdict du modèle automatique dans le cloud, pas un vrai virus). Chaque version a une nouvelle empreinte, donc il faut la déclarer à Microsoft après chaque publication. C'est gratuit.

1. Télécharger l'installeur **publié** (`Nightglass_<version>_x64-setup.exe` sur la release GitHub), pas une build locale : l'empreinte n'est pas la même.
2. Sur <https://www.microsoft.com/wdsi/filesubmission>, se connecter et choisir **Software developer** (traité en priorité, en quelques heures à 2 jours).
   - Product : Microsoft Defender Antivirus (Windows 10/11)
   - Company name : MarcDownHQ
   - File : l'installeur (et `nightglass.exe` installé s'il a été détecté)
   - Detection name : celui affiché dans Sécurité Windows → Historique de protection (s'il y en a un)
   - What do you believe this file is? : Incorrectly detected as malware/malicious
   - Additional information :
     > Nightglass is an open-source IPTV player (MIT license) built with Tauri. Source and CI builds: https://github.com/MarcDownHQ/nightglass. It loads libmpv for video playback, stores source credentials with DPAPI and uses the Tauri updater.
3. Une fois le verdict « Not malware » reçu, mettre les définitions à jour (PowerShell admin) : `& "$env:ProgramFiles\Windows Defender\MpCmdRun.exe" -SignatureUpdate`.
4. Si l'app a été mise en quarantaine : la réinstaller, ou la restaurer depuis l'Historique de protection. Éviter « Autoriser sur l'appareil », qui autorise ce nom de menace partout.

## Tests

```powershell
cargo test --workspace   # les tests de plugin-host compilent plugin-example : rustup target add wasm32-wasip2
npm test   # Vitest : règles de classement, messages d'erreur, chapitres, qualité, traduction française complète
```

Tests d'intégration (facultatifs, contre de vrais serveurs) :

```powershell
$env:NG_M3U = 'https://iptv-org.github.io/iptv/countries/fr.m3u'
$env:NG_EPG = 'https://xmltvfr.fr/xmltv/xmltv.xml'
cargo test -p nightglass-core --test integration -- --nocapture
```

`NG_XTREAM`, `NG_XTREAM_USER` et `NG_XTREAM_PASS` visent un serveur Xtream (Dispatcharr par exemple).

Le téléchargement du vrai module Widevine (environ 22 Mo, effacé ensuite) : `cargo test -p nightglass-core -- --ignored installs_google_s_cdm`.

Le vrai module chargé dans `nightglass-cdm`, jusqu'au challenge et jamais au-delà : `NIGHTGLASS_WIDEVINE_CDM=<chemin de libwidevinecdm> cargo test -p nightglass-cdm --test widevine`.

Les vecteurs de test publics d'Axinom (DASH `cenc`, CMAF `cbcs`) à travers le relais, sans leurs clés (un module de remplacement laisse les échantillons tels quels) : `NIGHTGLASS_NETWORK_TESTS=1 cargo test -p nightglass-core --test protected_streams -- --nocapture`, et avec `NIGHTGLASS_FFPROBE=1`, ffprobe lit le manifeste réécrit.

En debug, l'app lit les mêmes variables de test que la version macOS : `NG_SEED` (sources en JSON), `NG_SECTION`, `NG_ACTIVE`, `NG_PLAY`, `NG_EXPAND`, et `NG_KEYCHAIN_ACCOUNT` pour un fichier de sources à part. Elles sont décrites dans [src/lib/automation.ts](src/lib/automation.ts). `WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS=--remote-debugging-port=9222` ouvre la page aux outils de développement ; si Nightglass installé est déjà ouvert, donner à la build de test son propre profil avec `WEBVIEW2_USER_DATA_FOLDER`.

## Clavier

`↑↓` chaîne · `T` afficher les catégories du direct · `V` multi-vue · `←→` catégorie (en plein écran : ±10 s pour un film) · `Entrée` plein écran · `0–9` numéro de chaîne · `S` favori · `Ctrl+1…6` Home, Live, Guide, Movies, Series, Sources · `Ctrl+K` recherche · flèches dans le Guide : de programme en programme, `Page ↑/↓` 1 h plus tôt / plus tard · `Espace` lecture / pause · `Échap` quitter le plein écran (dans Live : arrêter) · `Ctrl+.` arrêter · `F11` plein écran de la fenêtre · `+` / `−` / molette sur l'image : volume · `M` muet · `N` épisode suivant · `Page ↑/↓` chapitre précédent / suivant en plein écran · `Alt+↑/↓` déplacer la chaîne dans sa liste de favoris · `R` enregistrer · `P` mini-lecteur · `L` revenir au direct · `Y` regarder ensemble (partager la chaîne, ou arrêter) · `J` rejoindre avec un code, ou resynchroniser · `Alt+1…4` tuile entendue en multi-vue.

## Traduire

L'interface est écrite en anglais dans le code ; chaque texte passe par `t()` ([src/lib/i18n.svelte.ts](src/lib/i18n.svelte.ts)) et le français est dans [src/lib/fr.ts](src/lib/fr.ts). `npm test` échoue si un texte n'a pas sa traduction ou si une traduction perd un `{paramètre}`.

## Licence

MIT, comme le reste du dépôt : voir [LICENSE](../LICENSE). `fetch-libmpv` télécharge volontairement la variante LGPL de libmpv : la version par défaut de mpv-winbuild est sous GPL, et imposerait la GPL à tout installeur qui l'embarque.

L'installeur embarque dans `licenses/` :

- la licence de Nightglass ;
- les textes LGPL-2.1, LGPL-3.0 et GPL-3.0 (libmpv et FFmpeg) ;
- la version exacte de libmpv (`libmpv-version.txt`, écrit par `fetch-libmpv`) ;
- les notices des crates Rust (`rust-crates.html`) ;
- [THIRD-PARTY-NOTICES.txt](licenses/THIRD-PARTY-NOTICES.txt).

Quand les dépendances Rust changent, régénérer les notices avec `npm run licenses` (il faut `cargo install cargo-about --features cli`).
