use super::{commands::read, deployment::*, *};
use anyhow::{Context, Result, ensure};
use windows::core::HSTRING;
fn find(query: Option<(&str, bool)>) -> Result<Vec<CatalogPackage>> {
    let manager = PackageManager::new()
        .context("WinGet API unavailable. Check the bundled runtime and App Installer.")?;
    let reference = manager.GetPackageCatalogByName(&HSTRING::from("winget"))?;
    let url = reference
        .Info()?
        .Argument()?
        .to_string()
        .to_ascii_lowercase();
    ensure!(
        url.starts_with("https://cdn.winget.microsoft.com/"),
        "The WinGet source is not the Microsoft community catalog."
    );
    let composite = CreateCompositePackageCatalogOptions::new()?;
    composite.Catalogs()?.Append(&reference)?;
    composite.SetCompositeSearchBehavior(if query.is_some() {
        CompositeSearchBehavior::RemotePackagesFromRemoteCatalogs
    } else {
        CompositeSearchBehavior::LocalCatalogs
    })?;
    let connection = manager
        .CreateCompositePackageCatalog(&composite)?
        .Connect()?;
    let catalog = connection
        .PackageCatalog()
        .context("Cannot connect to WinGet. Check source agreements and connectivity.")?;
    let options = FindPackagesOptions::new()?;
    if let Some((q, exact)) = query {
        let f = PackageMatchFilter::new()?;
        f.SetField(if exact {
            PackageMatchField::Id
        } else {
            PackageMatchField::CatalogDefault
        })?;
        f.SetOption(if exact {
            PackageFieldMatchOption::EqualsCaseInsensitive
        } else {
            PackageFieldMatchOption::ContainsCaseInsensitive
        })?;
        f.SetValue(&HSTRING::from(q))?;
        options.Selectors()?.Append(&f)?;
        options.SetResultLimit(80)?;
    }
    let result = catalog.FindPackages(&options)?;
    ensure!(result.Status()?.0 == 0, "WinGet catalog search failed.");
    let mut rows = vec![];
    for item in result.Matches()? {
        rows.push(item.CatalogPackage()?);
    }
    Ok(rows)
}
// Isolate the native WinRT provider. A stalled or failed catalog call must
// neither terminate the UI nor lose successful observations from other sources.
pub fn search(query: &str, exact: bool) -> Result<Vec<Package>> {
    ensure!(
        (2..=160).contains(&query.chars().count()),
        "Search must be 2–160 characters."
    );
    let text = read(
        "catalog",
        &[if exact { "--exact" } else { "--search" }, query],
    )?;
    Ok(serde_json::from_str(&text)?)
}
pub fn search_in_worker(query: &str, exact: bool) -> Result<Vec<Package>> {
    let _apartment = Apartment::enter();
    ensure!(
        (2..=160).contains(&query.chars().count()),
        "Search must be 2–160 characters."
    );
    let mut rows = vec![];
    let mut seen = std::collections::HashSet::new();
    for hit in find(Some((query, exact)))? {
        let id = hit.Id()?.to_string();
        if !valid_id(&id)
            || !seen.insert(id.to_lowercase())
            || exact && !id.eq_ignore_ascii_case(query)
        {
            continue;
        }
        let installed = hit.InstalledVersion().ok();
        let version = installed
            .as_ref()
            .and_then(|v| v.Version().ok())
            .unwrap_or_default()
            .to_string();
        let mut p = Package::new(
            format!("catalog:{id}"),
            WINGET,
            &id,
            &hit.Name()?.to_string(),
            &version,
        );
        if installed.is_some() && version.is_empty() {
            p.manual("Already installed. WinGet cannot read its version.");
        }
        // A text query uses the local WinGet index. Fetching a version can
        // download additional metadata for every match, even for a single label.
        // Resolve it only for an explicit ID before review and again at execution.
        if exact {
            let target = hit.DefaultInstallVersion().context(
                "WinGet could not load this release. Check your connection and try again.",
            )?;
            p.publisher = target.Publisher().unwrap_or_default().to_string();
            p.next = target.Version()?.to_string();
            if !valid_id(&p.next) {
                p.manual("This release version requires manual installation.");
            }
        }
        rows.push(p);
    }
    Ok(rows)
}
pub fn confirms(offers: &str, id: &str, version: &str, target: &str) -> bool {
    newer(version, target)
        && offers
            .lines()
            .filter(|line| {
                line.split_whitespace()
                    .collect::<Vec<_>>()
                    .ends_with(&[id, version, target])
            })
            .count()
            == 1
}
pub fn installed() -> Result<Vec<Package>> {
    let text = read("catalog", &["--inventory"])?;
    Ok(serde_json::from_str(&text)?)
}
pub fn installed_in_worker() -> Result<Vec<Package>> {
    let pins = read(
        WINGET,
        &[
            "pin",
            "list",
            "--output-locale",
            "en-US",
            "--disable-interactivity",
        ],
    )
    .unwrap_or_default();
    let offers = read(
        WINGET,
        &[
            "list",
            "--source",
            "winget",
            "--upgrade-available",
            "--output-locale",
            "en-US",
            "--disable-interactivity",
        ],
    )
    .unwrap_or_default();
    let unknown = pins.contains('…')
        || !(pins.contains("There are no pins configured.")
            || pins.to_lowercase().contains("pin type"));
    let mut rows = vec![];
    for hit in find(None)? {
        let (Ok(installed), Ok(target)) = (hit.InstalledVersion(), hit.DefaultInstallVersion())
        else {
            continue;
        };
        let id = hit.Id()?.to_string();
        if !valid_id(&id) {
            continue;
        }
        let meta = |field| installed.GetMetadata(field).unwrap_or_default().to_string();
        let mut scope = meta(PackageVersionMetadataField::InstalledScope);
        if scope.eq_ignore_ascii_case("system") {
            scope = "Machine".into();
        }
        let path = meta(PackageVersionMetadataField::InstalledLocation);
        let typ = meta(PackageVersionMetadataField::InstallerType);
        let mut codes = vec![];
        for list in [installed.ProductCodes(), installed.PackageFamilyNames()]
            .into_iter()
            .flatten()
        {
            for s in list {
                if !s.is_empty() {
                    codes.push(s.to_string());
                }
            }
        }
        codes.sort();
        codes.dedup();
        let version = installed.Version()?.to_string();
        let target = target.Version()?.to_string();
        let mut p = Package::new(
            format!("wg:{id}|{scope}|{path}|{}", codes.join(",")),
            WINGET,
            &id,
            &hit.Name()?.to_string(),
            &version,
        );
        p.scope = scope;
        p.path = path;
        p.codes = codes;
        p.publisher = installed.Publisher().unwrap_or_default().to_string();
        p.held = pins.split_whitespace().any(|k| k.eq_ignore_ascii_case(&id));
        if version.is_empty() || version.eq_ignore_ascii_case("unknown") {
            p.manual("WinGet cannot determine this installed version.");
        } else if hit.IsUpdateAvailable()? || confirms(&offers, &id, &version, &target) {
            p.next = target.clone();
        } else if newer(&version, &target) {
            p.manual("A newer catalog release exists but WinGet has not confirmed applicability.");
        }
        if unknown {
            p.manual("Unable to check WinGet pins. Review in WinGet.");
        }
        if typ.eq_ignore_ascii_case("portable") {
            p.manual("Managed portable package. Back up and update with WinGet.");
        }
        rows.push(p)
    }
    Ok(rows)
}
