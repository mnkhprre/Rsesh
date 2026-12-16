# Qenherkhopeshef Utils

Various reusable software packages used by JSesh.

## `org.qenherkhopeshef.guiFramework`

Small action/defaults helpers (`AppDefaults`, `BundledAction`, `BundledActionFiller`, `PropertyHolder`).

## `org.qenherkhopeshef.observable`

Event listener and publisher support (`EventSupport`, `ObservableEventListener`, `ObservableEventPublisher`, `ObservableEventSupport`).

## `org.qenherkhopeshef.swingUtils`

`org.qenherkhopeshef.swingUtils.portableFileDialog`
: A front-end for file choosers, hiding both `FileDialog` and `JFileChooser` behind a common interface.

`PortableToolKit`
: A facade hiding the GUI toolkit, so that headless mode can be used.

## `org.qenherkhopeshef.utils`

Generic utilities:

`PlatformDetection`
: Returns the platform currently used (Windows, MacOS, Linux).

`StringUtils`
: Generic string utilities.
