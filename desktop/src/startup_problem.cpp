#include "startup_problem.h"

#include <QMessageBox>
#include <QPushButton>

StartupProblem StartupProblem::fromCoreError(const QString &diagnostic)
{
    if (diagnostic.startsWith(QStringLiteral("conflict: agent.json ownership cannot be verified"))) {
        return {QStringLiteral("No se pudo comprobar si el perfil está en uso"),
                QStringLiteral("Comprueba que Ciacco esté cerrado, incluso junto al reloj, "
                               "y que tengas acceso al perfil. Luego pulsa «Reintentar».")};
    }
    if (diagnostic.startsWith(QStringLiteral("conflict: agent.json"))) {
        return {QStringLiteral("Ciacco ya está usando este perfil"),
                QStringLiteral("Si tienes abierta una versión anterior, cerrar la ventana no basta. "
                               "Junto al reloj, haz clic derecho en el icono de Ciacco y elige "
                               "«Salir». Luego pulsa «Reintentar».")};
    }
    if (diagnostic.startsWith(QStringLiteral("conflict: profile already owned"))) {
        return {QStringLiteral("El perfil está en uso"),
                QStringLiteral("Cierra la otra sesión de Ciacco que usa esta biblioteca. "
                               "Cuando termine de cerrarse, pulsa «Reintentar».")};
    }
    return {QStringLiteral("No se pudo iniciar Ciacco"),
            QStringLiteral("Comprueba que la unidad del perfil esté disponible, tenga espacio "
                           "libre y permita guardar cambios. Luego pulsa «Reintentar».")};
}

StartupProblem StartupProblem::profileUnavailable()
{
    return {QStringLiteral("No se pudo abrir el perfil"),
            QStringLiteral("Comprueba que la carpeta del perfil esté disponible y permita "
                           "guardar cambios. Luego pulsa «Reintentar».")};
}

StartupProblem StartupProblem::desktopBusy()
{
    return {QStringLiteral("La otra ventana de Ciacco no responde"),
            QStringLiteral("Espera a que Ciacco termine de abrirse o cerrarse y pulsa "
                           "«Reintentar». No se abrirá una segunda biblioteca.")};
}

bool StartupProblem::retry(bool smokeMode) const
{
    if (smokeMode) {
        qCritical("Ciacco: %s", qPrintable(title));
        return false;
    }

    QMessageBox dialog;
    dialog.setWindowTitle(QStringLiteral("Ciacco"));
    dialog.setTextFormat(Qt::PlainText);
    dialog.setIcon(QMessageBox::Warning);
    dialog.setText(title);
    dialog.setInformativeText(action);
    auto *retry = dialog.addButton(QStringLiteral("Reintentar"), QMessageBox::AcceptRole);
    auto *quit = dialog.addButton(QStringLiteral("Salir"), QMessageBox::RejectRole);
    dialog.setDefaultButton(retry);
    dialog.setEscapeButton(quit);
    retry->setFocus();
    dialog.exec();
    return dialog.clickedButton() == retry;
}
