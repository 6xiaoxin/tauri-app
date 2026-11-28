import JavaScriptObfuscator from 'javascript-obfuscator'
import type { ObfuscatorOptions } from 'javascript-obfuscator'
import type { Plugin } from 'vite'

export interface ObfuscatePluginOptions {
  disabled?: boolean
  obfuscateVendor?: boolean
  options?: ObfuscatorOptions
}

const DEFAULT_OBFUSCATOR_OPTIONS: ObfuscatorOptions = {
  compact: true,
  controlFlowFlattening: true,
  controlFlowFlatteningThreshold: 0.4,
  deadCodeInjection: true,
  deadCodeInjectionThreshold: 0.2,
  debugProtection: false,
  disableConsoleOutput: true,
  identifierNamesGenerator: 'hexadecimal',
  log: false,
  numbersToExpressions: true,
  renameGlobals: false,
  selfDefending: false,
  simplify: true,
  splitStrings: true,
  splitStringsChunkLength: 8,
  stringArray: true,
  stringArrayCallsTransform: true,
  stringArrayCallsTransformThreshold: 0.5,
  stringArrayEncoding: ['rc4'],
  stringArrayIndexShift: true,
  stringArrayRotate: true,
  stringArrayShuffle: true,
  stringArrayWrappersCount: 2,
  stringArrayWrappersChainedCalls: true,
  stringArrayWrappersParametersMaxCount: 4,
  stringArrayWrappersType: 'function',
  stringArrayThreshold: 0.75,
  target: 'browser',
  transformObjectKeys: false,
  unicodeEscapeSequence: false,
}

export function vitePluginObfuscate(pluginOptions: ObfuscatePluginOptions = {}): Plugin {
  return {
    name: 'vite-plugin-obfuscate',
    apply: 'build',
    generateBundle(_outputOptions, bundle): void {
      if (pluginOptions.disabled === true) {
        return
      }

      const mergedOptions: ObfuscatorOptions = {
        ...DEFAULT_OBFUSCATOR_OPTIONS,
        ...pluginOptions.options,
      }

      for (const item of Object.values(bundle)) {
        if (item.type !== 'chunk' || !item.fileName.endsWith('.js')) {
          continue
        }

        const isAppChunk = item.moduleIds.some(
          (id) => !id.includes('node_modules') && !id.startsWith('\0'),
        )
        if (pluginOptions.obfuscateVendor !== true && !isAppChunk) {
          continue
        }

        item.code = JavaScriptObfuscator.obfuscate(item.code, mergedOptions).getObfuscatedCode()
      }
    },
  }
}
