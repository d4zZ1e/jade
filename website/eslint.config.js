import js from '@eslint/js'
import tseslint from 'typescript-eslint'
import vue from 'eslint-plugin-vue'
import prettier from 'eslint-config-prettier'

export default tseslint.config(
  {
    ignores: [
      'node_modules/**',
      'dist/**',
      'coverage/**',
      'playwright-report/**',
      'test-results/**',
    ],
  },
  js.configs.recommended,
  ...tseslint.configs.recommended,
  ...vue.configs['flat/recommended'],
  {
    files: ['**/*.vue'],
    languageOptions: { parserOptions: { parser: tseslint.parser } },
    rules: {
      // Vue SFC 中的 TypeScript 名称与 DOM 类型交由 vue-tsc 检查。
      'no-undef': 'off',
      'vue/multi-word-component-names': ['error', { ignores: ['App'] }],
    },
  },
  {
    files: ['**/*.{ts,js,vue}'],
    rules: {
      'prefer-const': 'error',
      'arrow-body-style': ['error', 'as-needed'],
      'arrow-parens': ['error', 'always'],
      'no-restricted-syntax': [
        'error',
        { selector: 'FunctionDeclaration', message: '命名函数使用 const handler = () => {}。' },
        { selector: 'FunctionExpression', message: '函数表达式和对象方法使用箭头函数。' },
        {
          selector:
            'VariableDeclaration[kind!="const"] > VariableDeclarator[init.type="ArrowFunctionExpression"]',
          message: '箭头函数必须使用 const 绑定。',
        },
      ],
    },
  },
  prettier,
)
