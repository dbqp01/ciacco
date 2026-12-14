#pragma once

#include <QString>

// This is intentionally a display-only error. Never forward raw engine
// diagnostics (which may include local paths) into QML or a native dialog.
struct StartupProblem {
    QString title;
    QString action;

    static StartupProblem fromCoreError(const QString &diagnostic);
    static StartupProblem profileUnavailable();
    static StartupProblem desktopBusy();

    bool retry(bool smokeMode) const;
};
