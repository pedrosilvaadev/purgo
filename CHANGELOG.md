# Changelog

## 0.1.0 (2026-12-16)


### Features

* **categories:** add category catalog with path expansion ([f437c98](https://github.com/pedrosilvaadev/purgo/commit/f437c98efd56b05bf79ba1f923d6d1c1c45d70b8))
* **categories:** add scan levels and risk badges ([aab5b0d](https://github.com/pedrosilvaadev/purgo/commit/aab5b0d56411a50611568f259cac28491dbdcdcc))
* **categories:** drill into category contents before cleaning ([04ef6b9](https://github.com/pedrosilvaadev/purgo/commit/04ef6b94e603eb87850b7a8c80614a21d452f762))
* **cleaner:** add dry-run mode and cleaning history ([7e96ed7](https://github.com/pedrosilvaadev/purgo/commit/7e96ed76ed4398f76a83344fba183e3f0ed472dc))
* **cleaner:** add recycle bin screen ([31421fc](https://github.com/pedrosilvaadev/purgo/commit/31421fcd46be4bf5dbc6d216395492d3851e897c))
* **cleaner:** build validated clean plans ([5fc2ebc](https://github.com/pedrosilvaadev/purgo/commit/5fc2ebc0f2e1a7db2718492c783f09959e86042d))
* **cleaner:** execute clean plans with progress and cancellation ([e8b86a7](https://github.com/pedrosilvaadev/purgo/commit/e8b86a743a662509211be8c5e77f8a7d82f927e0))
* **cleaner:** report byte-level progress while deleting ([a9ac168](https://github.com/pedrosilvaadev/purgo/commit/a9ac168444c4b44023c71689f4705bcae6ebd36c))
* **cleaner:** show total cleaned in the current session ([a11d9ce](https://github.com/pedrosilvaadev/purgo/commit/a11d9cef9fe356586c5134e143ecaf6f48f4d803))
* **cleaner:** support admin-only categories via elevation ([29bc7c4](https://github.com/pedrosilvaadev/purgo/commit/29bc7c48b18b148d3fbb1988192d45f15c241ab2))
* **duplicates:** add content-based duplicate finder ([76145cf](https://github.com/pedrosilvaadev/purgo/commit/76145cfaf246d13451db87ebfface40b9251f947))
* **i18n:** add portuguese and english translations ([c4e5edd](https://github.com/pedrosilvaadev/purgo/commit/c4e5edd54f106f19dd42287433dd136ae8d794d8))
* **release:** add signed auto-updater with update banner ([5acbd5d](https://github.com/pedrosilvaadev/purgo/commit/5acbd5d507894eb27599d7b2f834c2e0b079882e))
* **safety:** add path authorization guard ([b9cae4c](https://github.com/pedrosilvaadev/purgo/commit/b9cae4c93f621ce73d35d7d65f1226d0e8371426))
* **scanner:** add large files finder ([2eda9c6](https://github.com/pedrosilvaadev/purgo/commit/2eda9c652db2938a25ce4e8472fe55d7780b68d7))
* **scanner:** add parallel directory size calculation ([c2f20db](https://github.com/pedrosilvaadev/purgo/commit/c2f20db5ee2f88789f48b98ba6b25d2b8c912db8))
* **scanner:** detect running apps that own a category ([645e703](https://github.com/pedrosilvaadev/purgo/commit/645e703be5584871973f5ab3d1d79e9aec1d3037))
* **scanner:** expose scan_categories command with progress events ([06b6c26](https://github.com/pedrosilvaadev/purgo/commit/06b6c261db47d75cae0c132b843e41d84ba2b5e4))
* **scanner:** find stale node_modules folders ([581167d](https://github.com/pedrosilvaadev/purgo/commit/581167d5c6ec99e27d4255a215bb141466f08584))
* **settings:** add settings screen with persistence ([1aa860c](https://github.com/pedrosilvaadev/purgo/commit/1aa860ccf1972574d4065764abdb983ec60765af))
* **spacelens:** add sunburst disk map ([9c98acf](https://github.com/pedrosilvaadev/purgo/commit/9c98acfc649b51c6c5199a8ee6b40abc96277046))
* **startup:** list and toggle startup items ([ce8147a](https://github.com/pedrosilvaadev/purgo/commit/ce8147aea353726a906e8f81f9987290a4930b6c))
* **tray:** add tray icon and scheduled scan notifications ([d4e6915](https://github.com/pedrosilvaadev/purgo/commit/d4e6915f4d963172ae16361936c30a269d835cff))
* **ui:** add category lists with clean confirmation flow ([d7142b7](https://github.com/pedrosilvaadev/purgo/commit/d7142b7ae7f71832803f48dc8d0407994e2af433))
* **ui:** add design tokens and base components ([1f48461](https://github.com/pedrosilvaadev/purgo/commit/1f4846165caef9209f80d8cbea07a357ef85d921))
* **ui:** add sidebar navigation and disk usage header ([1156f1c](https://github.com/pedrosilvaadev/purgo/commit/1156f1c8b4773b7b7bf2e11dbe01679817215a01))
* **ui:** add smart scan screen ([2ead841](https://github.com/pedrosilvaadev/purgo/commit/2ead84102c77dfd8f8ee4930520202024bd8800d))
* **ui:** restyle with a futuristic dark-first theme ([460a1c0](https://github.com/pedrosilvaadev/purgo/commit/460a1c0cd2673591ab0747e12fb545c55c8e327a))
* **ui:** sort item lists by name, size and detail ([0caa7e9](https://github.com/pedrosilvaadev/purgo/commit/0caa7e9c1cf9bb3cb2df8bb3640fbe65be2af9c0))


### Bug Fixes

* **categories:** treat shader cache as caution so games do not stutter ([3c9c770](https://github.com/pedrosilvaadev/purgo/commit/3c9c77071f160da5d7671b3c83d87ea7a59de2b9))
* **ui:** address accessibility audit findings ([8e9d2d1](https://github.com/pedrosilvaadev/purgo/commit/8e9d2d1a69bb136e1e2e456c99cfc27702c76c78))
* **ui:** keep dialog footer visible when content overflows ([a7cb819](https://github.com/pedrosilvaadev/purgo/commit/a7cb81969d863882073d88b272dae6a94ec5aa89))
* **ui:** keep tooltips inside the window and above list rows ([09afa1b](https://github.com/pedrosilvaadev/purgo/commit/09afa1bb4027ed92c41e5260df32210ac97f0218))


### Performance

* **scanner:** tune parallel walk for large profiles ([8823519](https://github.com/pedrosilvaadev/purgo/commit/8823519dcd54e96e713bb1b3defd73091429cfcd))


### Documentation

* **repo:** add game and network boost discovery ([b51cc64](https://github.com/pedrosilvaadev/purgo/commit/b51cc643161e4bb6a73b1162cee7140c4ffb5a8d))
* **repo:** add readme, license and community files ([320a083](https://github.com/pedrosilvaadev/purgo/commit/320a0832c8552f3ec1ca354aecee2733d4197785))
* **repo:** add user guide, faq and category contribution guide ([e5ab227](https://github.com/pedrosilvaadev/purgo/commit/e5ab227399d43686c150f755a230969e1d2758b9))
* **repo:** mark phase 6 done in plan status ([359b9ba](https://github.com/pedrosilvaadev/purgo/commit/359b9ba07ea9c66184eb7949451899f982f01183))
* **repo:** mark steps 7.1 to 7.4 done in plan status ([1e5317e](https://github.com/pedrosilvaadev/purgo/commit/1e5317e57d93f5045319fad02301baf0409c0873))
* **repo:** plan phase 8 ux refinements ([18adf11](https://github.com/pedrosilvaadev/purgo/commit/18adf1144ec6fd0f057c2d278ac8e04071d9ef04))
* **repo:** record gaming module decisions and roadmap ([585184a](https://github.com/pedrosilvaadev/purgo/commit/585184a9dec4dffa1ce1fc7893463f4c158561e9))
* **repo:** record phase 3 progress in plan status ([e7d3e79](https://github.com/pedrosilvaadev/purgo/commit/e7d3e79226b41e2a70757df9e53846df12fbaa23))
* **repo:** record phase 7 progress in plan status ([4d48dc2](https://github.com/pedrosilvaadev/purgo/commit/4d48dc207ae6aa152cef8793c6027b0b8c7880d8))
* **repo:** update plan status after gaming planning ([3ec6dd5](https://github.com/pedrosilvaadev/purgo/commit/3ec6dd5af24be5db3bc228c3bc4b241c68945f8c))
* **repo:** update plan status after phase 1 ([7dd95ea](https://github.com/pedrosilvaadev/purgo/commit/7dd95ea9c379e25ea41159094beefe8777093b52))
* **repo:** update plan status after phase 2 ([4c06dfd](https://github.com/pedrosilvaadev/purgo/commit/4c06dfd92c7e6216913adf111c263d12daa78d42))
* **repo:** update plan status after phase 3 ([d6cb7d8](https://github.com/pedrosilvaadev/purgo/commit/d6cb7d85c9b02cacd4dd87280e5eb569818326ff))
* **repo:** update plan status after phase 4 ([4ffe60e](https://github.com/pedrosilvaadev/purgo/commit/4ffe60e3d4d624845ff62a533c4b363b2ce7f03d))
* **repo:** update plan status after phase 5 ([802dd7a](https://github.com/pedrosilvaadev/purgo/commit/802dd7a36fa1a3bf85649071e57137815b4b86b8))
* **repo:** update plan status after phase 8 ([6029ce6](https://github.com/pedrosilvaadev/purgo/commit/6029ce673a23497bed14ec015700c3e163e46095))
