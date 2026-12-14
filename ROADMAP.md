# Feuille de route

Cette feuille de route regroupe les chantiers prévus et les décisions déjà prises.
Voir aussi le [glossaire](brain/glossary.md), les [choix techniques](brain/decisions.md) et les [tâches en attente](TODO.md).

## Lecture protégée : repli quand Windows ou macOS refuse Widevine (VMP)

Sous Windows et macOS, le module Widevine de Google est vérifié par VMP (Verified Media Path). Un service peut refuser
une licence à un hôte qui n'est pas un navigateur reconnu : HTTP 403, code propre au service (`MRDRM-609`), ou licence
sans les clés attendues. Ce refus n'est pas encore testé, et il n'y a pas de repli.

- [ ] Détecter le refus VMP à la lecture, pour chaque service, et le distinguer des autres erreurs de licence.
- [ ] Repli : faire tourner le module Linux de Google dans un invité Linux livré avec l'app (un émulateur en mode
  utilisateur sous Windows, une VM légère sous macOS), servi par le même protocole que l'assistant natif
  (`Backend { program, args }` dans `windows/drm`).
- [ ] La voie décodeur doit marcher aussi dans l'invité : les images décodées repassent par la mémoire partagée.
- [ ] Message clair quand ni le module natif ni le repli n'obtiennent de clé.
