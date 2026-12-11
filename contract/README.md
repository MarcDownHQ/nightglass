# Le contrat des plugins Nightglass

[wit/provider.wit](wit/provider.wit) décrit ce qu'un plugin exporte et ce que l'app lui offre : le paquet WIT
`nightglass:provider`. Ce que fait l'app de chaque appel est dans [windows/README.md](../windows/README.md#plugins).

Le dossier se publie de deux façons, à partir des mêmes fichiers :

- **La crate Rust `nightglass-plugin`** : le contrat, ses liaisons déjà générées et une macro `export!`.
- **Le paquet WIT**, sur ghcr.io (`ghcr.io/marcdownhq/nightglass/provider`), pour un plugin écrit dans un autre
  langage.

## Un plugin en Rust

```toml
[dependencies]
nightglass-plugin = { git = "https://github.com/MarcDownHQ/nightglass", tag = "contract-v0.6.1", features = ["license"] }
```

```rust
use nightglass_plugin::types::{Catalog, Config, Error, ProviderInfo};

struct MyPlugin;

impl nightglass_plugin::Guest for MyPlugin {
    fn describe() -> ProviderInfo { /* ... */ }
    fn load_catalog(config: Config) -> Result<Catalog, Error> { /* ... */ }
    // stream-url, catchup-url, episodes, movie-url, episode-url
}

impl nightglass_plugin::license::Guest for MyPlugin {
    // seulement avec la fonctionnalité `license`
}

nightglass_plugin::export!(MyPlugin, license);
```

Chaque interface facultative a sa fonctionnalité Cargo, `filter`, `license` et `sharing`, qui n'apporte que ses liaisons : le
plugin exporte les interfaces que nomme son `export!`, quelles que soient les fonctionnalités qu'une autre crate du
même build allume. Le code généré nomme la crate `nightglass_plugin` : ne pas la renommer dans `Cargo.toml`, et
passer à `export!` un nom de type, pas un chemin. Le plugin se compile pour `wasm32-wasip2`. [plugin-example](../windows/plugin-example)
s'en sert avec les trois interfaces.

`sharing` (depuis 0.6.1) sert à un plugin dont certaines chaînes ne doivent pas passer aux invités d'une synchronisation
qui ne les ont pas : `shareable` dit si une chaîne peut l'être. Sans cette interface, toute chaîne en clair peut l'être ;
une chaîne chiffrée ne l'est jamais.

## Un plugin dans un autre langage

Le monde du plugin inclut celui du contrat et exporte les interfaces facultatives dont il se sert :

```wit
package moi:mon-plugin;

world plugin {
    include nightglass:provider/provider@0.6.1;
    export nightglass:provider/license@0.6.1;
}
```

[wkg](https://github.com/bytecodealliance/wasm-pkg-tools) récupère le contrat dans `wit/deps`, avec un fichier de
verrouillage, en lisant [registries.toml](registries.toml) qui dit où vit l'espace de noms `nightglass` (copié dans le
projet du plugin, mais pas sous le nom `wkg.toml`, que wkg lit comme le manifeste du projet) :

```sh
wkg fetch --config registries.toml
```

L'outil du langage (componentize-py, jco, TinyGo...) fabrique ensuite le composant à partir de ce monde.

## Faire évoluer le contrat

Le cœur, le monde `provider`, ne casse jamais un plugin entre deux rebasages :

- **Une nouvelle possibilité est une interface facultative.** Elle apporte ses propres types et ses propres
  fonctions, et l'app regarde au chargement si le plugin l'exporte. Elle ne change pas les enregistrements du cœur, car
  y ajouter un champ casse tous les plugins déjà compilés. Une interface qui n'a besoin que de types existants entre
  dans `nightglass:provider` à la version corrective suivante (0.6.1) : l'app et wasmtime tiennent 0.6.0 et 0.6.1 pour
  compatibles, dans les deux sens. Une interface qui a besoin de nouveaux types vit dans son propre paquet,
  `nightglass:<nom>@0.1.0`, jusqu'au rebasage.
- **Le rebasage**, à une version majeure de l'app : les interfaces facultatives qui ont fait leurs preuves rejoignent
  le cœur, les champs attendus entrent dans ses enregistrements, et `nightglass:provider` change de version (0.6.0
  puis 0.7.0 : le contrat reste en 0.x pour l'instant). C'est le seul moment où le cœur change.
- **L'app garde la version précédente du cœur** au moins une version de l'app après un rebasage : le plugin-host
  embarque son WIT figé ([windows/plugin-host/wit](../windows/plugin-host/wit)) et le traduit vers le cœur actuel.

## Publier

Une fois la PR fusionnée, l'étiquette `contract-vX.Y.Z` sur master lance [contract.yml](../.github/workflows/contract.yml),
qui vérifie que l'étiquette, `Cargo.toml` et `provider.wit` portent la même version, puis publie le paquet WIT sur
ghcr.io. La crate se prend directement à cette étiquette. Le premier paquet publié est privé sur ghcr.io : le rendre
public une fois, dans les réglages du paquet.
