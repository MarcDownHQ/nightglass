# Le site de Nightglass

La page produit, en anglais (`/`) et en français (`/fr/`) : [nightglass.marcdown.dev](https://nightglass.marcdown.dev). Astro, sortie statique, sans adaptateur ni framework.

```sh
cd site
npm install
npm run dev       # http://localhost:4321
npm run build     # vérifie les types puis écrit dist/
```

## Mettre en ligne

Le workflow [Site](../.github/workflows/site.yml) vérifie et compile les changements de `site/` et du workflow sur les pull requests. Sur `master`, il publie automatiquement ces changements après compilation. Pour republier le site, lancez le workflow manuellement sur `master`.

Seule l’étape de publication reçoit le secret GitHub `CLOUDFLARE_API_TOKEN` du dépôt. [wrangler.jsonc](wrangler.jsonc) configure le compte Cloudflare et le domaine `nightglass.marcdown.dev` qui sert `dist/`.

Pour publier depuis `site/` en local, avec un compte Cloudflare connecté (`npx wrangler login`) :

```sh
npm run build && npx wrangler deploy
```

## Versions de l’application

À chaque ouverture, le navigateur demande à GitHub la [dernière version publiée](https://api.github.com/repos/MarcDownHQ/nightglass/releases/latest). La date, les liens des paquets, leurs tailles et les sommes de contrôle correspondent à la même version. Sans JavaScript ou si GitHub ne répond pas, le tableau renvoie à la page permanente de la dernière version. Publier une version ne demande aucune modification du site ni de déploiement.

Les deux pages Astro partagent les mêmes composants. Le changement de langue remplace uniquement les fragments et attributs marqués `data-i18n`. Les lecteurs, les rappels et la session en cours restent en place.

## Structure

```
src/copy.ts            tous les textes, en et fr, du même type
src/scripts/downloads.ts  version et fichiers publiés sur GitHub
src/pages/             index.astro (en), fr/index.astro
src/components/        une section par fichier ; Page.astro les assemble
src/styles/global.css  les jetons du style « nuit » de DESIGN.md, puis chaque section
src/tv/                les cinq chaînes : grille (schedule), dessin (scenes), écrans (screen), lecteur (player)
src/scripts/           ce que la page branche dessus : direct, guide, multi-vue, regarder ensemble
```

## Le design

La page est une télé qui marche. Nightglass n'a pas de contenu à montrer (il lit les sources de l'utilisateur), donc la page dessine le sien : cinq chaînes inventées, peintes dans des `<canvas>` par `src/tv/scenes.ts`, avec une grille des programmes qui boucle sur 24 h à l'heure du visiteur (`schedule.ts`). Aucun flux vidéo externe.

Pour **Lune**, `scripts/sea.cpp` simule les vagues et le reflet de la lune. La boucle de huit secondes ne couvre que la mer. `lune.ts` conserve le ciel et les rochers de chaque cadrage, aligne le reflet sous la lune et anime le phare. Chaque écran lit la vidéo locale à son propre rythme, y compris en replay et dans la mini-fenêtre.

Le site sert directement les fichiers de `public/`. Pour refaire le rendu de la mer depuis `site/`, il faut g++, OpenMP, FFTW en simple précision et FFmpeg avec libx264.

```sh
bash scripts/render-sea.sh
```
