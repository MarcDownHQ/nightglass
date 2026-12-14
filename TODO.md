# À faire

Petits chantiers connus, pas encore commencés.

## Lecture protégée : voie décodeur, HLS

La vidéo que le module Widevine ne rend que décodée passe par `windows/core/src/relay/` ; pour le HLS, il reste :

- [ ] **Trou dans le son avant une coupure.** Broadpeak raccourcit parfois le dernier segment audio avant une
      `EXT-X-DISCONTINUITY` (5,55 s au lieu de 5,76 s sur RMC Découverte le 30/11) : le son a un trou de 213 ms que
      l'image n'a pas. Les horodatages restent justes, mais mpv saute le trou (« Invalid audio PTS ») et l'écart
      image-son monte à 200 ms puis retombe sous 10 ms en 3 s. Combler le trou par des trames AAC muettes, propres à
      chaque configuration du son. Environ une demi-journée.
- [ ] **Débit adaptatif.** Le relais choisit une seule variante, sous le plafond de hauteur, et s'y tient : sur une
      connexion faible, la lecture cale au lieu de baisser de qualité. Changer de variante change la taille des images,
      donc réinitialise le décodeur et relance le flux que lit mpv (courte coupure). Version simple : descendre d'une
      variante après plusieurs attentes de suite, environ une demi-journée. Version complète, avec mesure du débit :
      1 à 2 jours.
- [ ] **HLS basse latence.** Segments partiels (`EXT-X-PART`, `EXT-X-PRELOAD-HINT`) et rechargement bloquant de la
      playlist. Aucune chaîne connue ne le sert au desktop : à faire quand une chaîne en aura besoin. 1 à 2 jours.

## Lecture protégée : relais et assistant

- [ ] **Adresses absolues d'une `SegmentList`.** `windows/core/src/relay/dash.rs` ne réécrit les adresses absolues que
      dans un `SegmentTemplate`. Un `SegmentURL@media` ou un `Initialization@sourceURL` absolu reste tel quel : le
      lecteur va chercher le segment chiffré sur le CDN sans passer par le relais, et la lecture échoue. Les nommer
      chacun par une ressource du relais, comme les segments d'un `sidx`. Environ une demi-journée.
- [ ] **Clé perdue en cours de lecture, au déchiffrement seul.** Le relais ne retire une représentation qu'à
      l'ouverture : quand une rotation de clés ou un renouvellement de licence retire plus tard la clé de celle que mpv
      lit, ses segments répondent 502 et mpv s'arrête. Retirer la représentation du manifeste servi (direct) ou
      répondre par la représentation inférieure, comme le fait la voie décodeur. Environ une demi-journée.
- [ ] **Appels à l'assistant annulables.** `Helper::call` (`windows/drm/src/client.rs`) écrit sa trame en trois fois
      sous le verrou de stdin, dans le futur de l'appelant : un futur abandonné au milieu (un `timeout` ou un `select!`
      autour d'un appel) laisserait une trame tronquée dans le tube et perdrait l'assistant. Aucun appelant ne le fait
      aujourd'hui. Confier les trames entières à une tâche d'écriture par un canal, et retirer l'attente de `pending`
      quand l'appelant s'en va. Quelques heures.

## Tests

- [ ] Mesurer la couverture des lignes sur l’ensemble du projet, en excluant uniquement l’infrastructure de test.
      Compléter les tests pour atteindre 98 % et faire respecter ce seuil en CI. Les [vérifications actuelles](brain/architecture/testing.md)
      ne mesurent pas encore cette couverture.
