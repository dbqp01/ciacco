#pragma once

#include <QString>

// Qt's QV4 String.prototype.trim() strips QChar::isSpace and BOM, but only
// at the edges. For parity with existing QML text paths, never for opaque IDs.
inline QString ciaccoJsTrimmed(const QString &text)
{
    const auto space = [](QChar c) { return c.isSpace() || c.unicode() == 0xfeff; };
    qsizetype first = 0, last = text.size();
    while (first != last && space(text.at(first))) ++first;
    while (first != last && space(text.at(last - 1))) --last;
    return first == 0 && last == text.size() ? text : text.sliced(first, last - first);
}
