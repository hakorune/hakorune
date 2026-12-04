const fs = require('fs');
const path = require('path');

module.exports = function resolveRealBinary(command, wrapper) {
  const wrapperPath = fs.realpathSync(wrapper);
  const candidates = command.includes(path.sep)
    ? [path.resolve(command)]
    : (process.env.PATH || '').split(path.delimiter).map(dir => path.resolve(dir, command));

  for (const candidate of candidates) {
    try {
      const realPath = fs.realpathSync(candidate);
      // install-hook.sh may have put the wrapper first on PATH.
      const executable = realPath === wrapperPath ? candidate + '.original' : candidate;
      if (fs.realpathSync(executable) === wrapperPath || !fs.statSync(executable).isFile()) {
        continue;
      }
      fs.accessSync(executable, fs.constants.X_OK);
      return executable;
    } catch (error) {
      if (!['ENOENT', 'EACCES', 'ENOTDIR', 'ELOOP'].includes(error.code)) {
        throw error;
      }
    }
  }
  return null;
};
