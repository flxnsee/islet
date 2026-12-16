# Release banners

Choose the banner that matches the version change. Keep the version number
in the heading so the same artwork works for every release.

For GitHub release notes, copy the line under the banner and replace
`TAG` with the full release tag, including the leading `v`. This keeps
the artwork tied to that release.

![Islet major update](major.webp)

```md
![Islet major update](https://raw.githubusercontent.com/flxnsee/islet/TAG/docs/releases/major.webp)
```

![Islet minor update](minor.webp)

```md
![Islet minor update](https://raw.githubusercontent.com/flxnsee/islet/TAG/docs/releases/minor.webp)
```

![Islet patch update](patch.webp)

```md
![Islet patch update](https://raw.githubusercontent.com/flxnsee/islet/TAG/docs/releases/patch.webp)
```

In [CHANGELOG.md](../../CHANGELOG.md), use a relative path below the
version heading. For example, a minor release uses this line.

```md
![Islet minor update](docs/releases/minor.webp)
```
