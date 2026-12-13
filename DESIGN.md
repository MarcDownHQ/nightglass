# Nightglass — Design

Pas de texte décoratif, pas d'ornement : chaque élément à l'écran sert à naviguer ou à informer.

## Style « nuit » (depuis la 0.3)

Un style sombre et calme, le même sous Windows et macOS : surfaces légèrement plus claires que le fond, bordures fines, une seule couleur d'accent. Il remplace le style néon des premières versions.

| Token | Valeur | Usage |
|---|---|---|
| `bg` | `#090b10` | fond |
| `surface` / `raised` / `hover` | `#10131b` / `#171b26` / `#1f2432` | panneaux, boutons, survol |
| `border` / `border-strong` | blanc à 7 % / 14 % | séparations, contours des champs |
| `text` / `soft` / `muted` / `faint` | `#eef1f7` / `#c5cbd7` / `#98a1b2` / `#6c7486` | texte, texte secondaire, mentions |
| `accent` / `accent-wash` | `#8fa8ff` / le même à 13 % | sélection, action principale, progression ; fond de ce qui est sélectionné |
| `lit` / `lit-ink` | `#eef1f7` / `#0b0e15` | ce qui a le focus à la télécommande, et son texte |
| `live` | `#ff5a4e` | « En direct », enregistrement |
| `fav` | `#f5c451` | favoris |

Police : **NG Sans** sur toutes les plateformes (Mona Sans sous OFL, renommée et embarquée, `scripts/build-font.py`), avec un axe de graisse et un axe de largeur. Large (`.display`, 112 %) pour ce dont l'écran parle : son titre, le programme en cours, le nom d'un film. Étroite avec chiffres alignés (`.mono`, 88 %) pour les heures, les numéros et les compteurs. Icônes : Segoe Fluent Icons sous Windows, NG Icons (les mêmes glyphes tirés de Fluent UI System Icons, `scripts/build-icons.py`) ailleurs et dans l'interface télévision. Navigation : barre verticale à gauche ; la barre du haut garde le titre de l'écran, la source, la recherche et, sous Windows, les boutons de fenêtre (macOS garde ses feux tricolores).

## Trois interfaces

Les mêmes données et le même lecteur, trois façons de les tenir en main. `device.form` choisit (`src/lib/device.svelte.ts`) : selon l’appareil. Sur ordinateur et téléphone, le réglage « Interface » permet aussi de passer en mode télévision. Sur Android TV, ce mode reste actif pour que la télécommande permette toujours de naviguer. Chaque interface est chargée à la demande, dans son dossier.

| Interface | Où | Dossier | Principe |
|---|---|---|---|
| **Ordinateur** | Windows, macOS, Linux | `src/lib` (`DesktopShell.svelte`) | Souris et clavier, colonnes, barre de titre. |
| **Téléphone** | Android, écran tactile | `src/phone` | Une colonne, onglets en bas, pages qui s'empilent, feuilles qui montent du bas, cibles de 44 px, lecteur en page puis en plein écran paysage, mini-lecteur au-dessus des onglets. |
| **Télévision** | Android TV, ou un ordinateur branché sur une télé | `src/tv` | Dessinée pour 960 × 540 et lue depuis le canapé ; tout se fait avec les flèches, OK et Retour. |

Ce qui est commun vit dans `src/lib` sous forme de classes d'état sans rendu (`liveTabs`, `homeFeed`, `searcher`, `titlePage`, `guideActions`) : une interface ne refait que l'affichage.

### Télévision : le focus

- **Ce qui a le focus est éclairé** : lignes et boutons passent en blanc lune, les images prennent un anneau et avancent. Rien d'autre ne bouge.
- **Les flèches suivent la géométrie** (`src/tv/focus.ts`) : l'élément le plus proche dans la direction demandée. Un groupe (`data-focus-group`) se souvient de son dernier élément, un mur (`data-focus-wall`) retient le focus, une couche (`data-layer`, dialogue, menu) le garde tant qu'elle est ouverte.
- **OK** agit, **OK maintenu** ouvre le menu de l'élément (favori, guide, masquer, marquer comme vu).
- **Retour** défait une chose à la fois (`src/tv/back.ts`) : panneau, commandes du lecteur, lecteur, page, puis le menu de gauche, puis l'accueil, puis la sortie.
- **Dans le lecteur** : haut et bas parcourent la liste de départ, gauche ouvre les chaînes et leur programme à côté de la vidéo, droite ou OK montre les commandes. « Plus » regroupe le transfert, la séance partagée et les flux disponibles ; sur un film, gauche et droite avancent et reculent par pas qui grandissent. Les chiffres de la télécommande composent un numéro de chaîne.
- **Saisie** : OK sur un champ ouvre un clavier à l'écran ; la recherche a sa propre grille de lettres.

## Passer d’un écran à l’autre

Sur un appareil associé et libre, l’accueil propose de reprendre la lecture en cours sur un autre écran. La détection seule ne lance aucune vidéo. Une demande explicite de transfert ouvre une confirmation si le second écran est disponible. L’écran de départ attend la fermeture effective du lecteur et le délai éventuel du fournisseur avant d’autoriser le nouveau départ. Un échec ou une déconnexion ne relance aucun lecteur automatiquement.

## Règles

1. **La vidéo passe avant tout.** Aucune animation d'ambiance, aucun effet appliqué sur l'image vidéo elle-même.
2. **L'accent signale l'état.** Il veut dire « sélectionné », « en cours » ou « action principale ». Le reste est neutre.
3. **Des libellés clairs.** Les mots qu'on attend (Direct, Guide, Recherche, Sources, Maintenant, Ensuite), sans jargon inventé.
4. **Accessibilité.** Tout se pilote au clavier.

## Écrans

| Écran | Contenu |
|---|---|
| **Accueil** | Reprendre la lecture, favoris, chaînes récentes, émissions en cours et à venir, replays, films, séries, rappels et enregistrements locaux. Les rubriques vides disparaissent. |
| **Direct** | Trois colonnes : catégories (recherche, épinglage), chaînes (étoile par chaîne), aperçu avec ses commandes et « À suivre ». |
| **Guide** | Grille des programmes, replay quand la source le permet. |
| **Films / Séries** | Grille d'affiches, « Ma liste », reprise de lecture ; saisons et épisodes d'une série. |
| **Lecteur** | Vidéo plein cadre ; en-tête (chaîne, horaires du programme, pistes audio, sous-titres, flux), barre de buffer à glisser, retour au direct, panneau des chaînes, Arrêter, Réduire, enregistrement. Masqués quand la souris ne bouge pas. |
| **Recherche** (Ctrl K, ⌘K sur Mac) | Chaînes, programmes, films et séries, avec logo, numéro, catégorie, programme en cours et qualité. |
| **Sources** | Liste des sources, ajout (M3U, Xtream, Stalker), export et import des réglages. |

## Clavier

Voir [windows/README.md](windows/README.md#clavier), ou `?` / `F1` dans l'app. Sous macOS, `⌘` remplace `Ctrl` et `⌥` remplace `Alt`.
