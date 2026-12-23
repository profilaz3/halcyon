-- Crash reports people chose to send (see src/crash.js). Only totals: nothing
-- here says who sent a report or links two reports. '' means not known.
CREATE TABLE crashes (
  day INTEGER NOT NULL,
  version TEXT NOT NULL,
  part TEXT NOT NULL,
  place TEXT NOT NULL,
  package_format TEXT NOT NULL,
  distro TEXT NOT NULL,
  cosmic TEXT NOT NULL,
  gpu TEXT NOT NULL,
  reports INTEGER NOT NULL,
  times INTEGER NOT NULL,
  PRIMARY KEY (day, version, part, place, package_format, distro, cosmic, gpu)
) WITHOUT ROWID;
