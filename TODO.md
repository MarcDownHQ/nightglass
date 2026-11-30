# À faire

Petits chantiers connus, pas encore commencés.

## Lecture protégée : voie décodeur, HLS

La vidéo que le module Widevine ne rend que décodée passe par `windows/core/src/relay/` ; pour le HLS, il reste :

- [ ] **`EXT-X-DISCONTINUITY`.** Les horodatages sont pris tels que les segments les donnent : à une coupure (pub,
      changement de programme en direct), ils sautent ou repartent de zéro, et mpv cale ou désynchronise l'image et le
      son. Décaler les horodatages pour qu'ils restent continus, et réinitialiser le décodeur si la configuration du
      codec change. Environ une demi-journée à une journée. À faire avant RMC BFM Play.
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
- [ ] **Appels à l'assistant annulables.** `Helper::call` (`windows/drm/src/client.rs`) écrit sa trame en trois fois
      sous le verrou de stdin, dans le futur de l'appelant : un futur abandonné au milieu (un `timeout` ou un `select!`
      autour d'un appel) laisserait une trame tronquée dans le tube et perdrait l'assistant. Aucun appelant ne le fait
      aujourd'hui. Confier les trames entières à une tâche d'écriture par un canal, et retirer l'attente de `pending`
      quand l'appelant s'en va. Quelques heures.
