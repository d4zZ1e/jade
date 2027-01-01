import { defineComponent, h } from 'vue'
import type { Component, Plugin } from 'vue'
import { NMessageProvider } from 'naive-ui'
import { mount } from '@vue/test-utils'
import type { VueWrapper } from '@vue/test-utils'

export const mountWithMessage = <T extends Component>(
  component: T,
  options: { attachTo?: HTMLElement; global?: { plugins?: Plugin[] } } = {},
): VueWrapper => {
  const Host = defineComponent({
    name: 'MessageTestHost',
    setup: () => () =>
      h(
        NMessageProvider,
        { max: 3 },
        {
          default: () => h(component as Component),
        },
      ),
  })
  return mount(Host, options)
}

export const messageText = (): string =>
  Array.from(document.querySelectorAll('.n-message'))
    .map((element) => element.textContent?.trim() ?? '')
    .join('\n')
